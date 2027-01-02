# ADR-035: Claude Code with a running image, for application development: an MCP endpoint in the image over stdio (`manytalk mcp`) and Streamable HTTP (`manytalk serve --mcp`), one handler mapped onto the web tools' operations; application projects with a sources root of their own, which write-back alone reaches; a Claude Code plugin with skills, its documentation and its evals

Status: Accepted as built (2026-11-29, the administrator's decisions D157 and D160, at release
0.7.0 of 2026-11-29; proposed 2026-11-19; reviewed and revised the same day, the findings and
their resolution at the end; its questions decided by the administrator the same day, D119: as
recommended, except a
separate token for `/mcp`, question 9, and several workspaces by handle, question 10; section J,
recovery, proposed the same day, its questions decided on 2026-11-20 by D122: every one as
recommended; section K, Claude Code and the browser on one image and several writers of one
project, without a project lock (the administrator's decision D139 and their direction of
2026-11-24), proposed on 2026-11-24 and revised the same day for that direction and after an
independent review, its questions open). Written at the
administrator's request of 2026-11-19 (Context); documents only, no code changed.
Date: 2026-11-19
Spec: §28.1, §28.2, §28.3, §28.6, §30.1, §31; §9 to §20 for the skills. ADR-005, -007, -008,
-009, -011, -012, -013, -014, -017, -021, -024; the administrator's decisions D2, D6, D37, D42,
D43, D119, D121.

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

- *The web tools' protocol* ([web-tools.md](../../understand/architecture/web-protocol.md), "Protocol"; ADR-008, ADR-021 D): JSON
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
  (`crates/manytalk/src/test.rs`) and keeps the tests apart: Level 0's predictor started afresh
  before each, and after each a schedule script the test left installed uninstalled, the
  fault-injection scope cleared and the `Transcript` service drained. A test that calls
  `runSchedule:during:` installs a schedule script for the whole runtime (ADR-011 A.1). In the
  image, `TestRunner isolated` runs each test as the fork of a `TaskScope` of its own and records
  its outcome as data (`corpus/SUnit`), with no selection by package or selector, no time limit and
  none of that hygiene.
- *The boot* (ADR-009 Decision 1): `build` runs `Smalltalk bootstrap` — every class's class-side
  `initialize` — in the privileged boot process, whose allocations land in region 0 for the image's
  lifetime; a class defined at run time gets no such privilege (the administrator's decision D37,
  question 16; ADR-021 C.8). The boot plan refuses a method that two files define, and `build`
  writes the image with one plain write.
- *Dependencies* (ADR-007): the tooling crates are std only unless a record says otherwise.
- *The browser's latest operations*: WS-E10.1, merged, added `code.findClass { pattern, limit? }`,
  `code.references { name, from?, limit? }` (a class's references, paged),
  `code.removeProtocol { class, side, protocol, selectors? }` and each class's `superclassPackage`
  in `code.classes`, from which the page draws the hierarchy. WS-E10.2, in flight, adds the System
  reporter's `diag.system` and `system.collectGarbage`, and later, on the administrator's word,
  run-time setters of some parameters.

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
subscriptions, the Tasks extension and MCP Apps. (Section K, proposed on 2026-11-24, takes
elicitation and the tasks extension; the others stay aside. Amended as built by slice WS-MV3,
2026-11-24: elicitation in form mode is taken for the user's approval of a write that replaces
another writer's version and of a unit closed over files that differ from the image — on the
plain `tools/call` by 2026-07-28's multi round-trip request, in the legacy era by the server's
`elicitation/create` request, in an approval task by its `input_required` status —, and the
tasks extension (`io.modelcontextprotocol/tasks`: `tasks/get`, `tasks/update`, `tasks/cancel`,
modern requests alone) for the watch task and the approval task; `notifications/tasks`,
`tasks/list`, `tasks/result`, URL mode, sampling and roots stay aside.)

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

*Amended for 0.12 (the administrator's decision D273, 2027-01-01): what a project runs.* `#run : 'Account demo'`, optional, is
one expression as `--eval` takes one, a string. `manytalk run --project <dir>` evaluates it, and `--eval` wins over it.

- **The image carries it in the slot that was there.** `special_objects::ENTRY_POINT` of the image's root was declared as "the
  compiled `DoIt` run after loading, or `nil`" from the first image on, `run <image>` looked into it, and no build
  ever filled it. `build --project` now compiles the expression there (`build_application`'s `entry`), after the load step
  and in the finished image. So `run --project`, `run <image>` and `run --eval` are one path from the compiled method on, and
  output, exit status, signals and limits cannot differ. The image format, the layout and the bytecode stay.
- **When a wrong one is said.** The plan checks it before there is an image (`BootPlan::check_doit`), with its line and
  column in `project.st` (`RunExpression::position`). For `build`, and for `run` without `--eval`, it is an error, for `lint` a
  finding. For `serve`, `mcp`, `test` and `run --eval` it is a warning, and the image has no entry point: an error there would keep
  `serve` from starting after a class was removed in the browser, which may be the very place where somebody puts it right. A
  message that the class does not understand shows only when it runs. A value that is no expression, `3` or an empty string, is
  the same kind of fault and goes the same way (`ProjectHeader::run` keeps it with its place). Every place in these messages is
  one in `project.st`.
- **A quote that is not doubled** ends the string in the middle of the line, and then the header cannot be read. The message
  says so and shows the line as it is meant, where doubling the quotes makes an expression of it.
- **`verify --project` compares it** with the source of the image's entry point, since the corpus hash covers the packages
  alone. Adding `project.st` to the hash was weighed: it would have changed every project image's hash for a comment.
- **Without `#run` and `--eval`** nothing is built; the command shows the whole `project.st` with the line in it, for the
  line alone lacks the comma before it, and exits 2, as `run <image>` does for an image without an entry point.
- **Unknown keys** were passed over without a word, `#rum` too. They are still passed over, so that an older ManyTalk reads a
  later project, and every command that builds or lints the project warns of them.
- **The name.** B.7 (c) had thought of a `#start` that `run`, `serve` and `mcp` send at every start, in place of `initialize`. That
  is another thing, and was not taken; `#run` is called after the one command that evaluates it.
- **Left out.** The browser and the MCP endpoint do not know the expression: the image cannot read `project.st`, which lies
  outside its write grant, nor its own root. The start would have to hand it over as it hands over the packages' names
  (`WebTools spawnListenerOn:…applicationPackages:`, `McpHttp serveOn:…`). With that, a button and a tool could evaluate it in
  the workspace's way, and the reply to the removal of a class that it names could say so. A program gets no
  arguments either: a command line after `--`, a place in the host's settings and a primitive that answers them, refused in
  a transaction as the clock is, would be needed.

*Note (slice WS-CC3, 2026-11-25):* a binary Cargo built in a checkout,
`<checkout>/target/<profile>/manytalk`, had no corpus to find and needed `--kernel` — which kept
the Claude Code plugin's own server, which passes none, from serving a checkout's binary. After
the two places of G.1's order comes a third, narrow on purpose: when the executable's directory
(canonicalised) is `target/<profile>/` under a directory holding the workspace's `Cargo.toml` (a
`[workspace]` table), `crates/manytalk/Cargo.toml` and `corpus/`, that `corpus/` is the kernel's
(`session::find_corpus`, `session::checkout_corpus`) — for `--project` without `--kernel` alone,
never for the kernel image `run`, `test`, `serve` and `mcp` build when they find none (the slice's
review, m1: it would be written into any working directory). No `corpus/` further up the tree,
beside another workspace, under a `CARGO_TARGET_DIR` elsewhere or a cross build's
`target/<triple>/<profile>/` is taken; a `CARGO_TARGET_DIR` naming another checkout's `target/`
takes that checkout's corpus. The build's message names a corpus found so (`… (the cargo
checkout's that built this binary)`); [the command line](../../use/cli.md#a-checkouts-binary).

**B.3 The build reads several roots.** `manytalk build <root>… -o <image>` reads every root's
packages and orders them all by their requirements; a package name in two roots is an error, as a
name defined twice is today, and so is a method two files define, the boot plan's rule that B.5
keeps an application from breaking. The roots may stand in any order (*amended for 0.11.0*): the
kernel's is the one that defines the class `Object`, and the command puts it first
(`manytalk::project::kernel_first`). It went by the place before, so that an application named first
was taken for the kernel, and the boot ended in a fatal error. `--project <dir>` stands for the kernel's
root, then the project's sources root, with the image `<dir>/build/<name>.mtimage`; `verify`, `test`, `run`,
`serve`, `lint` and `mcp` take it too. The image's corpus hash covers both roots, so
`verify --project` proves both. The image is written to a temporary file beside its target and
renamed over it, so that no reader loads half an image (one plain write today). Nothing in the image
format, the bytecode or the runtime layout changes. The application's class-side initialisation is
B.7's.

**B.4 The image knows the application's packages.** The host reads the package names under the
project's sources root at start and hands them, with the grant, to the image
(`WebTools spawnListenerOn:assetsDir:sourcesDir:` gains the set; the spelling is the slice's). A
package defined at run time under a project joins the set, since it has no other root. No package
record and no image changes.

**B.5 Write-back reaches the application's files, never the kernel's.** Under a project the grant is
the project's sources root, confined by the host as `--sources-dir` is today (the class, extension
and `package.st` files of a package directory one level below; `mt_net::sources`), and the writer
writes only packages of the application's set. A method belongs to the kernel unless it is filed
under an extension category of an application package. Every change that would alter what the
kernel's root defines is **refused before effect** (ADR-021 D.2's rule), with the fix in its text:

- saving a kernel method that exists, under any category, an application's extension category
  included: such an override would change the kernel's behaviour for every process of the image, and
  the next `build --project` would refuse the method two files define (question 4);
- removing a kernel method, and removing a protocol of a kernel class (`code.removeProtocol`);
- a class defined into, moved into or removed from a kernel package (ADR-021 C.6 refuses `Kernel-*`,
  `System` and `SUnit` already; under a project every package of the kernel's root);
- a kernel class's header changed, or a new version of a kernel class.

New extension methods on a kernel class — selectors it does not define — stay allowed, filed under
an extension category of an application package (`*Shapes`), the Tonel convention by which
`Integer >> isSquare` lands in `src/Shapes/Integer.extension.st`; one saved on a kernel class
without such a category is refused with that fix. The rules bind every tool under `--project`, the
browser's included, so that one image never has two rules. Without `--project` nothing changes:
`--sources-dir` writes what it wrote.

**B.6 Parcels.** This record takes from M10's parcels — the roadmap's "parcels loaded as transfer
units", which would travel as the ownership facility of §4.17 to §4.20, sections about transfer
units, not about code — a named set of packages with requirements, kept apart from the kernel, whose
origin the image knows. It waits for them for loading an application into a running image without a
rebuild, unloading it, versioned dependencies between applications, a binary form, a home for
overrides of kernel methods (question 4) and several applications in one image. Until then an
application's image is built from both roots — and built afresh at every start of `manytalk mcp`
(C.3).

**B.7 The application's class-side initialisation** (question 5). Running the application's
class-side `initialize` methods in the boot, as the kernel's run, would put application code into
the privileged boot process — a departure from ADR-009 Decision 1, which gives that privilege to the
kernel's boot, and from D37's question 16 and ADR-021 C.8, which deny it to classes defined at run
time — and would make an application class behave one way built from its files and another way
defined by the agent in the image. The options:

- (a) **After the boot, unprivileged** — recommended, and decided by D119. The boot initialises the
  kernel's classes alone; a load step of `build --project`, after the boot and before the save, runs
  the application's class-side initialisation in the packages' requirement order in an ordinary
  process: the forms' facilities allocated as `classDefine` allocates them (ADR-021 C.8's default
  a′), a hand-written `initialize` under ADR-011 E.3 as a run-time class's. A built application
  class and one the agent defines then follow one rule, and the saved image needs nothing at its
  start. Running the step at every start instead of in the build was weighed: it repeats the work,
  and a failing `initialize` would fail a start late rather than the build. Cost: an `initialize`
  that stores a fresh identity object into a class-side binding fails the build with C.8's text, the
  refusal `define_class` gives.
- (b) **In the boot**, with ADR-009 Decision 1 amended to admit application code: no new step, but
  the kernel's privilege extended to every application, each `initialize`'s allocations in region 0
  for the image's lifetime, a defect in one a shared-storage defect, and the asymmetry with classes
  defined in the image kept.
- (c) **An explicit entry point**: the build runs no application `initialize`; `project.st` names an
  entry point (`#start : 'Shapes start'`) that `run`, `serve` and `mcp` send in an ordinary process
  at start. Explicit, but code written for standard Smalltalk's class-side `initialize` (D6) runs
  nothing until rewritten.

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

**C.2 Both eras of the protocol.** The endpoint is dual-era. It serves 2026-07-28 statelessly:
`server/discover` answers the supported versions — `2026-07-28`, `2025-11-25` and `2025-06-18`,
every revision it serves —, the capabilities `tools` and `resources`, `serverInfo`
`{ name: "manytalk", version: <release> }` and the `instructions` of E.9; an unsupported version is
answered with `UnsupportedProtocolVersionError`; every result carries `resultType: "complete"`, and
the cacheable ones (`tools/list`, `resources/list`, `resources/templates/list`, `resources/read`)
carry `ttlMs` and `cacheScope` — `private`, an hour for the tool list, fixed for a release, and none
for a resource read. A legacy client that opens with `initialize` is served by the revision it
negotiates, for the stdio process or, over HTTP, in a legacy session: there the endpoint mints an
`Mcp-Session-Id` per `initialize`, which scopes request ids, so that a `notifications/cancelled`
cancels its own client's request and never another legacy client's that used the same id; the
image's state is held in workspaces named by handles, never in a legacy session (C.4). Claude Code's
v2 runtime speaks the modern revision, its v1 runtime and most other clients the legacy one; the
legacy half is `initialize`, `notifications/initialized`, `ping`, the session id and C.5's
cancellation rule.

**C.3 stdio: lifecycle and process model.**

- *Start.* `manytalk mcp --project <dir> [runtime options]` takes the project's lock
  (`<dir>/build/mcp.lock`, holding its pid: a second `manytalk mcp` for the same project — a second
  Claude Code session in it — is refused at once with a message on standard error naming the holder,
  and a lock whose holder is gone is taken over; as built by WS-MC1b, the operating system's lock on
  the file, which a holder's death releases, killed or not — on Windows, since slice WS-K35, on
  `<dir>/build/mcp.held` beside it, so that the pid stays readable), removes the temporary files an
  interrupted write left in the sources root (`.<name>.writing-<pid>-<n>` of a process that is gone,
  each named on standard error), builds the image afresh from both roots into `<dir>/build/` (B.3;
  the kernel's build takes under a second on the release machine, the application's adds its own),
  loads it, grants the project's sources root (B.5) and starts the endpoint. The build's messages go
  to standard error: standard output carries MCP messages alone, one per line. Without a
  `project.st` the command serves the kernel image with no write grant and takes no lock, and
  `image_info` says so; it never fails for want of a project. *Amended as built by WS-MV5 (K.7,
  K6 (b); the administrator's decisions D139 and D140):* the lock is a **marker that refuses no
  start**. The process that takes it writes the project and says what it is in
  `<dir>/build/mcp.writer` (`manytalk mcp` over stdio, `manytalk serve` and its port); a second
  `manytalk mcp --project` — a second Claude Code session in it — or `serve --project` finds it
  held and **serves the project read-only**: it names the writer on standard error, in
  `image_info` (`readOnly`), at the page (a banner) and in the refusal of every write (`readOnly`,
  before any effect), keeps no journal, removes no temporary, and builds and loads an image of its
  own (`build/<name>.readonly-<pid>.mtimage`, removed at its stop). It browses, evaluates and tests,
  and sees the writer's writes as files changed on disk (K.8). When the writer ends — killed or
  not, the system releases its lock — the next start writes, taking the lock over. *Amended as
  built by WS-MV10 (K.7's take-over):* a read-only process takes writing over while it runs. The
  process that holds its floor — the supervisor's parent, which holds the lock across restarts, or
  a browser-only `serve --project` itself — tries the lock every two seconds; once it holds it, it
  writes `mcp.writer`, removes what a writer's start removes and tells its body, which opens the
  project's change journal and then the host's floor; the image's tools write once it started the
  journal, and its next reply, `image_info` and the page say so. Of two read-only processes one
  wins the lock and the other names it. The take-over writes no file: what the writer changed
  stays refused by the compare until it is taken in (K.8) or the process restarts from the files.
- *The channel* (amended as built by WS-MC1b). The host reads standard input in its watcher thread
  and queues each line; the endpoint's carrier (`McpStdio`) takes them one at a time between its
  slices through a read primitive, and writes each outgoing message through a write primitive,
  which a writer thread of the host puts on standard output — the two host primitives
  `stdioReadLine` and `stdioWriteLine` (`SystemStdio`), granted under `manytalk mcp` alone and to
  the process that serves the endpoint alone: no evaluation, tab or test writes a forged message
  to the client or takes one of its requests (`Host::admits`; the slice's review, m1). The
  first draft had the host hand each line, between two executor slices, to the endpoint's queue, as
  it hands the reports of unhandled errors to the `Transcript` service; the image takes the lines
  instead, which needs no doit or process per message and keeps their order (the slice's notes).
  Rust moves lines; parsing, dispatch and every rule are corpus code (ADR-008's "Rust serves bytes
  only"). The channel is built over any reader and writer, so that the image's body runs unchanged
  as a supervisor's child over the pipe pair to its parent (J.6, J.9).
- *Output.* Transcript output goes to the endpoint's buffer (E.5) and to standard error, never to
  standard output — the host's transcript device copies it there. Standard error passes a writer
  thread through a bounded queue: what a client does not read is dropped and counted, and a closed
  standard error ends nothing (the review's m2). The token, which stdio does not need, is printed
  nowhere. `--trace-file <file>` (WS-MC1b) copies every line in and out to a file
  readable by its user alone, for reading a client's behaviour.
- *Stop.* The end of standard input, and `SIGINT` or `SIGTERM` — or `SIGHUP`, a closed terminal, by
  the administrator's decision D139, as built by WS-K38 with the same handler and flag —, are a
  clean stop: every workspace's
  evaluation cancelled and every workspace closed, the `Transcript` service drained, the lock
  released, exit 0. That matters on macOS, where Claude Code does not close standard input but sends
  `SIGINT`, then `SIGTERM` 100 ms later and `SIGKILL` 400 ms after that; on Windows it closes
  standard input and ends the process tree 300 ms later. The signals are caught with `signal` from
  the C library, behind `mt-platform`'s safe wrapper (the administrator's decision D127,
  2026-11-20; ADR-007's note of that day): its handler only sets a flag, which ends the channel's
  input; the image then has 350 ms for its stop, after the end of the input 5 s, and a stop it does
  not finish in time exits 1, the lock released all the same (WS-MC1b). A signal during the start
  is acted on between its steps; the build and the image's load are single steps of the host's and
  run to their end first, after which the command stops before serving, exit 0 (the review's m4).
  A stop the kill overtakes loses nothing a
  clean stop would keep: the image is never saved (A7), and every file is whole, since `fileWrite`
  writes a temporary file and renames it over the target (ADR-021 D.8). A change that rewrites
  several files — a class's file and its extension files — writes all its temporaries first and
  renames them one after another, so that a kill can leave such a change half renamed: the next
  start's build or `git diff` shows it (F.5).
- *A crash* is a stop without the drain: Claude Code marks the server failed, and **Reconnect** in
  `/mcp` starts a fresh image from the files. What lived only in the image — objects, handles,
  changes made by evaluation and not written (F.3) — is gone; every written change is in the files.
  (As built by WS-RJ2, J.6: `manytalk mcp` is a supervisor, which restarts a crashed or hung image
  inside and answers the calls in flight; Claude Code marks the server failed only after three
  restarts within ten minutes.)
- *The browser on the same image* (optional): `--web-port <n> --token-file <file>` (the two go
  together) also starts the listener, so the developer can open the tools on the agent's image; the
  URL with its token goes to the file alone (D.3), and standard error names the file. A tab's
  **Cancel…** of a workspace's evaluation reaches the endpoint through the listener (C.4; WS-MC1b).
- *Windows.* The same: `manytalk.exe` is a native executable and needs no `cmd /c`; standard input
  is a pipe the host's thread reads; the 300 ms stop above.

**C.4 Workspaces** (the administrator's decision D119, question 10). An endpoint holds
**workspaces**, each opened by a tool call and named by a handle. `open_workspace { name? }` answers
`{ workspace, name, session }`: an opaque handle (`w` and 16 hex digits of operating-system
entropy), the name the caller gave or a number, and the session's number in the Processes view. Each
workspace is a **durable tool session** (D42's two processes) whose connection is an in-image
channel instead of a WebSocket: its front process answers at once, and its evaluator actor runs the
workspace's evaluations and test runs and holds the objects they answered. Every evaluating or
inspecting tool takes the handle (E.2) — `evaluate`, `inspect`, `release`, `run_tests` —, and a
missing, unknown or closed handle is a tool error naming the fix, "open a workspace". The code tools
and the diagnostics need none: the endpoint answers them from a session of its own, which evaluates
nothing; the code tools take the handle optionally, to report the changes made elsewhere (below).
The handles are the explicit state MCP's "Stateful Tools" asks for — arguments and results, never
connection state —, the same over both transports and both eras. On HTTP every holder of the MCP
token (D.3) may name every workspace: the handle is a name, not a capability, as MCP's guidance has
it for an authenticated server.

- *Closing.* `close_workspace { workspace }` cancels the workspace's running evaluation or test run,
  releases its inspected objects and closes its evaluator actor, as a durable session retires; its
  handle answers "closed" afterwards. The end of a `manytalk mcp` process and a server's stop close
  every workspace.
- *The bound.* An endpoint holds at most 8 workspaces. A workspace idle for an hour — no call naming
  it, no evaluation running — is closed; opening a ninth closes the least recently used idle one,
  and is refused, naming the eight, when none is idle. A workspace an agent forgot costs a front
  process and an idle evaluator for an hour at most. Both numbers are judgements, constants of the
  endpoint's class, revisited after use.
- *In the Processes view.* Each workspace is a session row, `session <n>` with the role `mcp` and
  its name, and its evaluator `session <n> evaluations`; `server.evaluations` lists its running
  evaluation, so a browser tab sees every agent's evaluation and cancels one with **Cancel…** as it
  cancels another tab's. `image_info` lists the endpoint's workspaces with their names, numbers and
  whether one evaluates.
- *The inspector's handles* are per workspace: each workspace's table holds 64 inspected objects,
  the oldest released first, and an object a workspace holds is its evaluator's (ADR-017 A.3), which
  another workspace cannot read (§28.2). A handle is meaningful only with its workspace; data passes
  between workspaces as values or through shared storage, as between processes.
- *Concurrency between workspaces.* Their evaluations run side by side, as two tabs' do — on
  separate workers under the parallel executor, interleaved under the reference executor —, and a
  long evaluation holds up its own workspace alone. Code changes from every workspace, the browser
  and evaluations meet in `PackageManager`'s turn, the one writer (ADR-021 C.1): no two compound
  changes interleave, and a save names the `epoch` it read the method at, so a method another
  workspace or the browser changed since is refused as `stale` (E.2), never overwritten unseen. The
  writer actor writes the files in the order of the changes, each turn rendering what the image
  holds then, so the files end with the image's latest state. Each workspace keeps the change
  records `SystemChangeNotifier` announces (ADR-021 C.7) and reports, in its next reply to a call
  naming it, those made elsewhere since its last call — kind, class, selector, epoch —, so that an
  agent learns of another's edit of a class it works on. Test runs in two workspaces at once share
  the image's global state: the workflow skill runs one at a time, and `manytalk test --project`
  isolates (E.3).
- *Over stdio* the handles work alike. There is one client, but Claude Code's subagents may each
  open a workspace and evaluate side by side through the one process; the process's end closes them
  all.

**C.5 Streamable HTTP: lifecycle and process model.**

- *Start.* `manytalk serve --mcp [--project <dir>] [--mcp-token-file <file>] [--mcp-tools read]`:
  the listener routes `POST /mcp` beside the page and `/ws`, and the endpoint starts with the
  server, with no workspace open. Under `--project` the command first takes C.3's project lock, as
  `manytalk mcp --project` does (amended as built by WS-MC3b): one endpoint writes a project's
  sources, and a second Claude Code session in the project attaches to the running server.
  *Amended as built by WS-MV5 (K.7, K6 (b)):* every `serve --project` takes it, `--mcp` or not —
  the marker D140 re-instated for a browser-only server, which D139 had withdrawn as a refusing
  lock —, and it refuses no start: a server that finds it held serves the project read-only, as
  C.3 says, naming the writer and how to attach to it (its port, from `build/mcp.writer`).
- *An exchange* (amended as built by WS-MC3). Each `POST` is a connection task, as every request is
  today (one request per connection, `Connection: close`). It checks the request (D.3) and, for a
  modern request, the protocol headers (`MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` against
  the body: `400` and `HeaderMismatch`; a legacy client sends `MCP-Protocol-Version` alone after its
  `initialize`), puts the message on the endpoint's inbox — a queue of many producers, the
  connection tasks and the listener, and one consumer, the endpoint's carrier; the first draft's
  hand-over through the listener's turns would have held every `POST` up to a listener's accept
  slice, 250 ms —, and waits for the reply on a queue of its own while it polls its socket. It
  answers `application/json`, or `text/event-stream` (its progress notifications, then the
  response; `X-Accel-Buffering: no`) once a notification of a request that carried a
  `progressToken` comes before the response: a call that answers before its first progress is a
  JSON object, whose status (`404` for an unknown method, `400` for `HeaderMismatch` or an
  unsupported revision) a stream's head could not carry. A notification is answered `202`. `GET`
  on `/mcp` is answered `405`, and `DELETE` ends a legacy session; `subscriptions/listen` is not
  offered in the first slices (the tool set is fixed for a release; E.7).
- *Cancellation.* Under the modern revision a response stream the client closed cancels that
  request (its socket read ends); under the legacy one only `notifications/cancelled` does, as its
  revision says a disconnect is not a cancellation.
- *Stop.* A `stop` line, the end of a watched standard input or **Stop server…** closes every
  workspace with the server; Claude Code retries five times, then marks the server failed.
  `SIGINT` and `SIGTERM` end the process at once, as before, after removing the token files (the
  administrator's decision D134; as built by WS-MC3b), and so does `SIGHUP` (D139, as built by
  WS-K38; one ignored at the start, under `nohup`, stays ignored). *On Windows, as built by
  WS-MC4 (D139):* a console's Ctrl-C and Ctrl-Break and its closed window do the same
  (`SetConsoleCtrlHandler`), the process ending with `0xC000013A`, as the console's default
  handler ended it before; a Ctrl-C inherited ignored stays ignored. A restart
  makes both tokens afresh, and the client's helper reads the MCP token's new file (D.3).
- *A crash* loses the image's state, as for the browser; the files keep every written change. (As
  built by WS-RJ2, J.6, J5 (b): under `--project` the server is a supervisor that binds the port
  once and keeps it and both tokens across its child's restarts — a restart of the server still
  makes them afresh, a restart of its image does not.)
- *Connections that send no request* (as built by WS-RJ3; its notes). A served port — `serve`'s,
  `serve --mcp`'s, the supervisor's held port, `mcp --web-port`'s — answers a connection only once
  it has sent its request's whole head, or a line of it presenting the page's or the MCP token;
  the others wait outside the image and the hop, at most a quarter of what the process's descriptor
  limit leaves once 64 are set aside (8 to 64; 48 at 256), ten seconds each, the oldest closed
  first once it waited 20 ms. A tab's WebSocket and an exchange's event stream have sent their
  heads and are never closed by this. An accept that finds no descriptor free is no error: a
  waiting connection is closed for the next one, or the accept waits.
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
- *Two tokens* (the administrator's decision D119, question 9). The page's token stays as it is:
  printed once on the serving line, presented as `?token=` by the page and the `/ws` upgrade
  (ADR-008). Under `--mcp` the server makes a second, the **MCP token**: 16 bytes of
  operating-system entropy, a `SessionToken` of its own, presented only as
  `Authorization: Bearer <token>` on `/mcp` — never in a query or a URL — and compared in constant
  time. Each opens its own routes alone: the page's token on `/mcp` is a wrong token, answered `401`
  with `WWW-Authenticate: Bearer`, MCP's status, before anything else about the request is read (the
  `Host` and `Origin` checks apart, which come first, as built by WS-MC3); the MCP token on the page
  or `/ws` is refused `403`, as a wrong token there is today.
- *The MCP token's file*: `--mcp-token-file <file>`, by default
  `~/.manytalk/tokens/<port>.mcp.token`, holds the MCP token alone — created afresh, readable by its
  user alone, removed at a clean stop and, by the administrator's decision D134 (WS-MC3b), at
  `SIGINT` and `SIGTERM`, and at `SIGHUP` (D139; WS-K38). Its place is in the user's home and
  outside every project,
  because Claude Code reads files under its working directory without asking: a token in the project
  would be the agent's for the reading. On POSIX the file has mode 0600; on Windows the directory
  under the user's profile inherits the profile's owner-only ACL, which the slice verifies (*as
  read by WS-MC4:* the user, `SYSTEM` and the Administrators, full control each, inherited by
  the directory and the files; a file named outside the profile takes its directory's access). The
  page's token goes to a file only when `--token-file <file>` asks (with the page's URL, under the
  same rules), for a script or for `mcp --web-port`; nothing in the agent's configuration names that
  file. *As built by WS-K53:* a server ended without its stop — `SIGKILL`, a crash, a console host
  that ends without its close event — leaves its token files, and each has a holder record in the
  default token directory (a file the server holds the operating system's lock on, which goes with
  the process however it ends, and the token file's kind, identity and path, no token): every later
  `serve` start, `manytalk mcp --web-port` start and `manytalk mcp header` remove the files of
  holders whose lock is free, each only while it is still the file written; a file no record names
  (written by 0.7.0 or earlier) is left and named.
- *Delivery*: Claude Code's `headersHelper` runs
  `manytalk mcp header --token-file <the MCP token's file>` — or, as built by WS-MC3,
  `manytalk mcp header --port <n>` for the default file of the server on port *n*, which keeps the
  user's home path out of a project's committed `.mcp.json` —, which prints
  `{"Authorization": "Bearer …"}`: the token is in no configuration file, and is read again on every
  connection and after a `401`. Whether Claude Code's debug logs record a helper's headers is
  unconfirmed (WS-MC3 reads them, and the guide warns if they do), and so is which shell runs a
  helper on Windows (WS-MC4; *as read by WS-MC4:* `manytalk mcp header --port <n>` prints the same
  header from PowerShell and from `cmd`, so either shell serves; which one Claude Code uses is the
  administrator's to read). A client without a helper may expand `${MANYTALK_MCP_TOKEN}` in its
  configured headers, set by its user from the file — unconfirmed for Claude Code, which reads some
  credential variables as empty in remote headers (WS-MC3). *As built by WS-K53:* the helper
  refuses, exit 1, a token whose server ended without its stop, with a text that says so, and
  removes its file, rather than print a header no server accepts.
- *Rotation*: both tokens are made afresh at every start and die with the server, neither reused nor
  derived from the other; a restarted server is reached without an edit, since the helper reads the
  new file.
- *Their paths*: the page's token travels on the serving line (standard output, once), in the page's
  address bar and the tab's `sessionStorage`, in the query of every `/ws` upgrade, with `--open`
  briefly on the command line of the program that opens the browser (`SECURITY.md`), and with
  `--token-file` in that file. The MCP token travels only from its file through the helper's
  standard output into Claude Code, and in the header of each `POST` over the loopback: never on a
  command line or in a process's environment, so no process listing shows it — listings show the
  files' paths, which are not secrets —, and never on standard output or standard error, in the
  transcript, a reply or a log (D.8).
- *The browser and the agent* no longer share a credential: the browser holds the page's token, the
  agent's client the MCP token, and neither opens the other's routes, so a leaked page URL opens no
  `/mcp` and a leaked MCP token no page. Under `--mcp-tools all` the MCP token grants evaluation, as
  the page's does: separate credentials, the same power over the image. The browser keeps its
  controls over the agents' work — **Cancel…** on a workspace's evaluation, **Stop server…** —,
  while an agent reaches the browser's sessions only as far as its tools do (`cancel_evaluation`,
  absent from the read-only profile).
- *`Origin`* (MCP's **MUST**): a request to `/mcp` that carries `Origin` is refused `403` unless it
  is the server's own (`http://127.0.0.1:<port>` or `http://localhost:<port>`); MCP clients send
  none.
- *`Host`* (DNS rebinding, a second line): every request — the page, the assets, `/ws`, `/mcp` —
  must name `127.0.0.1:<port>` or `localhost:<port>`, else `403`; and a `/ws` upgrade carrying
  another `Origin` than the server's is refused as `/mcp`'s is (browsers send `Origin` on every
  upgrade). The token still decides; these make a rebinding page fail before the token is read.
- *Bounds*: a body of 1 MiB at most (unchanged); results bounded by E.6. *As built by WS-RJ3:*
  a connection that has sent no request — neither its whole head nor a line presenting a token —
  never reaches the image: at most a quarter of the descriptor limit less 64 (8 to 64, 48 at
  macOS's 256) wait, ten seconds each, the oldest closed unanswered, so that a local process
  without a token takes neither the descriptors nor the accept (C.5; the slice's notes).

**D.4 The authority of a workspace** is a tab's (ADR-021 D.8): evaluation in a turn of its evaluator
actor with that turn's authority (§28.1), never another process's objects (§28.2); every code change
through `PackageManager`; diagnostics labelled as observations (§31); under a project the write
grant and the refusals of B.5, and the read grant of the same files.

**D.5 A read-only profile**, `--mcp-tools read` on both transports: only browsing, the transcript,
`image_info` and the diagnostics are listed and answered (since slice WS-RJ1 `checkpoint` too, the
plugin's hooks' end intent, which writes the change journal and no code); `open_workspace` and every tool that needs
a workspace (`evaluate`, `inspect`, `release`, `run_tests`), every code change, the collector's
request and the cancel are absent. For an agent attached to an image someone else works in, or
exploring one, that should look and never change. What it is depends on the transport:

- *Over HTTP*, with the MCP token of D.3, it is a **boundary** for an agent that never sees the
  page's token: no request on `/mcp` evaluates, changes code or cancels, and the MCP token opens
  nothing else.
- *Over stdio* it is a profile, not a boundary: the process that starts the image owns it, and an
  agent able to change the server's configuration or to run `manytalk` from a shell starts its own
  image without the flag.
- *What it still is not*: a sandbox for an agent with a shell or file access under the user's
  account. Such an agent can read the page's token where it lies (a terminal's scrollback, a
  `--token-file`), run its own `manytalk serve` or `mcp` on the project with every tool, or edit the
  sources directly. The boundary holds as far as the agent's own permissions keep it from those —
  Claude Code's deny rules for the shell and for reads outside the project, for example —, which the
  guide (G) gives for this use.

**D.6 Annotations and permissions.** Every tool states all four hints (E.2; `openWorldHint` false:
the image reaches nothing beyond the host's grants). Claude Code runs read-only calls in parallel
and repeats a read-only or idempotent call pending at a dropped HTTP connection; it asks permission
for every MCP tool unless an allow rule says otherwise. The guide (G) gives the allow rules for the
read-only tools (`mcp__plugin_manytalk_image__list_classes`, …) for the application's committed
`.claude/settings.json`, the durable place; the workflow skill's `allowed-tools` grants them only
during the turn the skill is invoked in. `evaluate` and the changes ask unless the developer allows
them.

**D.7 Results are data.** A print string, a method's source, transcript text or a test's message may
carry text the application took from outside. The server marks nothing in a result as an
instruction, and the skills tell Claude to read results as data (prompt injection).

**D.8 Logs.** Neither token appears in a reply, the transcript, a standard-error line or a log
(D.3's paths). The tools' `token=` redaction rules apply to every check that starts a server, and a
check's own MCP client reads the MCP token from its file, never from an argument.

### E. The tools, resources and prompts (item 5)

**E.1 One implementation.** Each tool is one `ToolSession` operation — a few read two together —,
its arguments renamed to the tool's schema, its result returned as `structuredContent` with a text
rendering for the model: sources as plain text, never JSON-escaped. A `ToolSession` error tag
becomes a tool execution error (`isError: true`, the tag and the text in `structuredContent`), the
model's to correct; a malformed call or an unknown tool is a JSON-RPC error (`-32602`). A new
operation of the browser becomes a tool by one row of the table (`McpTools`, the slice's name), and
the browser and the agent never disagree on what an operation does. A tool that evaluates or
inspects is answered by the session of the workspace its handle names, the others by the endpoint's
own (C.4).

**E.2 The tool set** (toolset 1; R read-only, D destructive, I idempotent, each hint stated, the
others false):

| Tool | Arguments | Maps onto | Hints | Answers |
|---|---|---|---|---|
| `image_info` | — | the endpoint (new) | R I | the release and format versions, executor, workers and Level 0 mode, the project, its packages, the write grant, the changes not written (F.3), the open workspaces, the toolset, the protocol revision |
| `open_workspace` | `name`? | the endpoint (new; C.4) | — | `workspace`, the handle; `name`; the session's number |
| `close_workspace` | `workspace` | the endpoint (new; C.4) | D I | — |
| `evaluate` | `workspace`, `source`, `arguments`?, `timeoutSeconds`? | `eval.evaluate` (+ `arguments`, new) | D | `printString` (cut, E.6), `className`, a `handle` for a value with state, `warnings`, the transcript written meanwhile; a failure's text, warnings and logical stack, each frame the receiver's class, the selector and whether it is a block, with no position in the source |
| `inspect` | `workspace`, `handle`, `from`?, `limit`? | `inspect.object`, `.fields`, `.elements`, `diag.owner` | R I | class, kind, hashes, descriptor, fields with handles, a page of elements, the owner (labelled diagnostic) |
| `release` | `workspace`, `handles` | `inspect.release` | I | — |
| `transcript` | `since`? | the endpoint's buffer (new; E.5) | R I | the pieces after the cursor, the next cursor |
| `list_packages` | — | `code.packages` | R I | names, class counts, `application` or `kernel` |
| `list_classes` | `package` | `code.classes` | R I | the classes with superclass, `superclassPackage`, kind, version, retired: the hierarchy is the caller's to draw, as the page draws it |
| `find_class` | `pattern`, `limit`? | `code.findClass` | R I | classes with their packages |
| `describe_class` | `class`, `identityHash`? | `code.class`, `code.protocols` (both sides) | R I | the Tonel header, comment, descriptor or schema, protocols with selectors |
| `method_source` | `class`, `side`, `selector` | `code.source` | R I | source, category, primitive, pragmas, `epoch` |
| `implementors`, `senders` | `selector`, `from`?, `limit`? | `code.implementors`, `code.senders` | R I | methods, with the special and inlined selectors' note |
| `class_references` | `class`, `from`?, `limit`? | `code.references` | R I | the methods referring to the class, a page at a time |
| `export_tonel` | `class` or `package` | `code.export` | R I | the Tonel text and its files |
| `classify_class` | `definition`, `package`?, `class`? | `code.classify` | R I | the change's kind and deciding properties (§28.6.1) |
| `save_method` | `class`, `side`, `source`, `category`?, `epoch` for a method that exists | `code.save` | D I | selector, epoch, warnings, the files `written`; `stale` when the method changed since its `epoch`, so that a browser's edit is never overwritten unseen |
| `remove_method` | `class`, `side`, `selector` | `code.removeMethod` | D I | epoch, the files `written` |
| `remove_protocol` | `class`, `side`, `protocol`, `selectors`? | `code.removeProtocol` | D I | the methods removed, the files `written` |
| `define_class` | `package`, `definition`, `comment`?, `newVersion`?, `methods`? | `code.defineClass` | D | name, kind, version, the change, written |
| `remove_class` | `class` | `code.removeClass` | D I | epoch, the file to delete by hand |
| `define_package`, `remove_package` | `name`, `requires`?, `comment`? | `code.definePackage`, `code.removePackage` | D | name, epoch, written |
| `run_tests` | `workspace`, `package`?, `class`?, `selector`?, `kernel`?, `timeoutSeconds`? | `test.run` (new; E.3) | — | counts and each test's outcome, message and stack |
| `diagnostics` | `view`, `limit`? | `diag.processes`, `.workers`, `.actors`, `.waitChains`, `.attempts`, `.levelZero`, `.grants`, `.collections`, `.system` (WS-E10.2), `lifecycle.regions`, `lifecycle.actors`, `server.evaluations` | R I | the view's records, the diagnostic views labelled as §31 observations |
| `cancel_evaluation` | `pid` | `server.cancelEvaluation` | I | — |
| `collect_garbage` | `compacting`? | `system.collectGarbage` (WS-E10.2) | I | the pause, the heap before and after |

Left out, each for a reason: `server.stop` and `server.cancelConnection` (the server is not the
agent's to stop); `inspect.id` (an evaluation with `arguments` answers `objectId` and reserves the
ID, §2.5, as the inspector's request does); `lifecycle.closeActor` (it closes only an actor whose
control the asking process holds, which a workspace's front process seldom does; an evaluation
closes what it spawned through its own control); the transcript's and the change events'
subscriptions (E.5, E.7); and WS-E10.2's run-time setters, until the administrator has said which
parameters may change, then a question of their own whether an agent may change them. `evaluate`'s
`arguments` are handles whose objects are the arguments of a block the source is,
`[:shape | shape area]`, valued in the evaluator: the standard form (D6), no new syntax; a new
optional argument of `eval.evaluate`. A handle names an object of its workspace's table of 64
inspected objects, the oldest released first: a released handle answers `notFound`, and the agent
evaluates again. The code tools take `workspace` optionally, to report the changes made elsewhere
since the workspace's last call (C.4).

*Since slice WS-MC5 (D160; its notes):* the texts of `save_method`, `define_class` and
`define_package` name a new target's base as the string `"absent"`, in quotes, and a write that
leaves `base` out is refused naming its reader and that string; `checkpoint`'s `label` closes a unit
even when nothing changed since the last; `image_info`'s journal lists the last units closed with
their labels and times, and `rewind_image`'s `unit` says where to find them.

**E.3 Tests in the running image** — a new operation,
`test.run { package?, class?, selector?, kernel?, timeoutMillis? }`, in a turn of the workspace's
evaluator, so that it is cancelled as an evaluation is.

- *The selection*: by default every test class of the application's packages (B.4); a package, a
  class or a selector narrows it; the kernel's tests (over 1 600) run only when one of their
  packages is named or `kernel` is true.
- *Each test* runs with `TestRunner isolated` — the fork of its own `TaskScope`, its outcome
  recorded as data — under a time limit (10 s by default, `manytalk test`'s under `--parallel`); the
  answer is
  `{ passed, failed, errors, skipped, tests: [{ name, outcome, message, stack, millis }] }`, at most
  a thousand tests listed.
- *Between tests* the run keeps `test.rs`'s hygiene in the image: Level 0's predictor started afresh
  before each test (`RuntimeDiagnostics resetLevelZeroPredictor`), and after each a schedule script
  it left installed uninstalled, the fault-injection scope cleared and the `Transcript` service
  drained (`Transcript flush`). A cancelled run restores the same before it answers. Where the image
  has no way to do one of these, uninstalling a left script among them, WS-MC2 adds the smallest
  primitive, with its line in `corpus/PRIMITIVES.md`.
- *Schedule scripts*: a test that calls `runSchedule:during:` installs a script for the whole
  runtime (ADR-011 A.1), which in a served image would steer the listener, every browser session and
  every agent's workspaces. In an image served by `serve` or `mcp`, `runSchedule:during:` therefore
  signals `TestSkipped` ("schedule scripts steer every process of a served image: run this test with
  `manytalk test --project`"), and the run reports such tests as skipped with that reason; their
  runner is `manytalk test`, which runs each in a fresh process.
- *What it is not*: the conformance runner. It runs in the live image with the session's changes and
  leftovers, under the session's executor, sleeping on the monotonic clock, with no seeds, no
  schedule scripts and no results file for `tools/conformance_results.py`; a test that leaves an
  actor or global state behind leaves it in the live image. It is the agent's quick check. The
  authority before a commit stays `manytalk test --project` (F.2), and conformance stays the gates'.
  `TestRunner` gains the selection and the limit (a parked test parks the runner today); useful to
  the browser too, as a Tests view later, not in this record.

**E.4 Long evaluations, cancellation and progress.**

- *A limit of its own*: `evaluate`'s `timeoutSeconds` (60 by default) cancels the evaluation through
  the session's own request when it passes, as `run_tests`' per-test limit (E.3) ends a test; the
  reply is a tool error naming the limit. An agent's runaway loop ends without a client's help.
  An evaluation that ends before its session reads the cancel is answered with its value.
- *Bounded by the client*: Claude Code ends a call idle for 30 minutes on stdio and 5 on HTTP
  (`CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT`). Whether progress notifications keep a call from idling, and
  whether Claude Code sends a `progressToken` at all, is unconfirmed (WS-MC1b and WS-MC3 read it).
  Until then `timeoutSeconds` is at most 1 500 on stdio and 240 on HTTP, below those windows, and
  the plugin's `.mcp.json` sets the server's `timeout`, a call's wall clock, to the stdio bound and
  a margin (H.2), so that the image's limit, not the client's, ends a long call and says why.
- *The client's cancel*: `notifications/cancelled` on stdio, a closed stream on modern HTTP — the
  session cancels that request's evaluation or test run as `server.cancelEvaluation` cancels its own
  (the turn unwinds at its next send, backward jump or park) and sends nothing more for it. A cancel
  of a browsing call is ignored: it has answered.
- *Progress*, for a request that carried a `progressToken`: `run_tests` reports the tests done of
  those selected, with the running test's name; `evaluate` every 5 seconds the seconds elapsed (an
  increasing value: one more than the last where a late round brings two within a second,
  `McpCall >> noteProgress:`) and the turn's steps from `diag.processes`. On HTTP progress needs the stream of
  C.5. Claude Code shows it in the background task's entry it makes after two minutes.
- *One evaluator per workspace*: a second `evaluate` in a workspace waits for the first; other
  workspaces evaluate meanwhile, and browsing and diagnostics answer at once.
- *An evaluation that waits at its error* (added 2026-12-31, D243, D267): `evaluate` with `waitAtError` answers when the
  evaluation begins to wait, and `answer_evaluation`, with a `timeoutSeconds` of its own, when it ends or waits again. The
  wait counts for neither limit and for none of the supervisor's; it has its own, the image's. The notes at the end have
  what a cancel ends.
- *A turn that does not end* (added by slice WS-LIM, 2026-12-23): the cleanup of an `ensure:` that
  has begun runs whole and cannot be cancelled (§8.3; ADR-003's amendment of slice WS-EN), so a
  cancelled turn may end late or never. Every cancel above — the limit's, the client's, a Processes
  view's — gives the turn a grace of 5 seconds; then the session answers without it: the turn was
  asked to stop and still runs, as the process named. It refuses further evaluations until the turn
  ends. A cancel is for the whole call: an inspection's later requests do not run, and one grace
  counts for all four. Nothing is ended inside its cleanup. The notes of the slice hold the details.

**E.5 The transcript.** The endpoint subscribes to the `Transcript` service at start and drains its
queue into one buffer for every workspace (64 KiB, numbered pieces): the Transcript is the image's.
`transcript { since }` answers what follows a cursor, and `evaluate`'s reply carries the pieces that
arrived during it — from any process, another workspace's among them, so labelled. Under stdio every
piece also goes to standard error.

**E.6 Sizes.** The MCP layer cuts `evaluate`'s print string at 10 000 characters, with a mark saying
how much was cut — `eval.evaluate` does not cut it today; the inspector cuts at 1 000 —; lists come
a hundred at a time and elements 64 at a time (the `ToolSession` limits). `export_tonel` declares
`_meta["anthropic/maxResultSizeChars"]` of 200 000 — a package's text is the one result that passes
Claude Code's 50 000 characters —, a key other clients ignore.

*What a client sends and an answer carries is bounded before anything is done with it* (2026-12-28),
since the endpoint reads, looks up and prints it in its own turn, in which it answers no other client:
a request's `id` and a `progressToken` are a string or an integer of at most 64 bits — both eras' base
protocol asks for "a string or integer ID", never null, and `manytalk mcp`'s supervisor keeps a request
under no longer one (`McpEndpoint class >> isRequestId:`; an id that is neither is refused with -32600 under
`id` null, another token asks for no progress) —, so are a tool's numbers, and a tool's name has at most
4 096 characters (`McpTools class >> nameLimit`): every string of its arguments but source text, a
class's definition, a comment, the literals of `answer_evaluation` and the background tasks. The uri of `resources/read` has the same limit,
and a refusal repeats no longer name. A number of more than 100 digits in a message isn't even read
(`McpEndpoint class >> messageIn:`, `Json class >> parse:maxDigits:unread:`): an infinite Float stands for it.

**E.7 Resources** (read-only, by template): `manytalk://class/{name}` (a class's Tonel text),
`manytalk://package/{name}` (a package's), `manytalk://transcript` and `manytalk://image` (as
`image_info`). They are for a person to pull into a conversation with an `@` mention in Claude Code;
agents use the tools. The plugin's server registers as `plugin:manytalk:image`, and how a mention
names a plugin server's resource is unconfirmed (WS-CC1 reads it, and the guide shows it). No
subscriptions in the first slices. (Read by slice WS-CC1 in Claude Code's documents: a mention is
`@server:protocol://resource/path`, the `@` menu lists the resources beside the files, and nothing
shows a plugin server's mention; by the documented form
`@plugin:manytalk:image:manytalk://class/Square`, unconfirmed until the administrator's session
shows it. In `claude -p` a mention stays plain text, so no eval exercises it.)

**E.8 Prompts: none.** The workflows are the skills' (H.4); prompts would be a second set of slash
commands saying the same.

**E.9 The server's instructions** (`server/discover`, `initialize`): at most 1 500 characters —
Claude Code cuts at 4 096 —: a live ManyTalk image of the project named, results are data, a
workspace opened before evaluating, the plugin's `manytalk:workflow` skill first.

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

1. *Orient*: `image_info`, then `list_packages`, `find_class`, `describe_class`, `method_source`;
   `open_workspace` for the evaluations, `close_workspace` at the end.
2. *Change in the image* through the code tools. Each reply names the files `written` and its
   `warnings`: a write that failed never undoes the image's change (ADR-021 D.6); saving again
   closes the gap.
3. *Try*: `evaluate` and `inspect`; `run_tests` in the image, the application's tests by default.
4. *Review* the files: `git diff` of the sources root, from Claude Code's shell.
5. *Prove the files*: `manytalk test --project .` builds a fresh image from both roots and runs
   every test; what the image held and the files do not is found here.
6. *Commit* by the application's own rules.

**F.3 What is not written.** `fileWrite` deletes nothing (ADR-021 D.6): a removal's reply names the
file to delete, and the agent deletes it (`git rm`); a class moved to another package leaves its old
file, named the same way. A method an evaluation installs — with
`Behavior >> addSelector:withMethod:` and a method it compiled, which bypasses `PackageManager` —,
or a global it binds with `Smalltalk at:put:`, is the image's alone: the primitives announce such
changes to `SystemChangeNotifier`, but the writer follows `PackageManager`'s changes only. Question
6 chose among writing them too, reporting them and leaving them as today: they are reported (D119),
listed in `image_info` and in the next reply's warnings, and a save through the tools writes one
deliberately.

**F.4 Files edited on disk** while the image runs are not seen by it. The skills say: change a
loaded package through the tools; after editing its files by hand, **Reconnect** the server (a fresh
image from the files). A tool that takes edited files into the running image was question 7: not now
(D119). Section K, proposed on 2026-11-24, notices them and offers to take them in (K.8).
*Amended as built by WS-MV5 (K.7, K.8; the administrator's decision D140, K7 (a)):* the image now
sees them. The host keeps each Tonel file's base — what the image last read, wrote or took in
there — and refuses a write over a file that changed since (`conflict`, never overwritten); the
image polls the files before every MCP call and every two seconds while a tab is connected, and a
file that differs is a change of the writer `disk`, target by target, that notifies whoever
registered the target, `image_info` listing it under `diverged`; a write of its class waits until
it is taken in — `adopt_changes` on the user's approval by elicitation, **Load from disk…** in the
browser — or the file is the image's again. Reconnect still works, and is the way for a package's
record and for a file the poll cannot read.

**F.5 A stop or a crash** loses the in-image state alone (C.3, C.5); the next start is a fresh image
from the files, and its build reports a change a kill left half renamed (C.3).

### G. The documentation (item 7)

A new page, `docs/use/claude-code.md`, **Developing applications with Claude Code**:

1. *What it is and what it is not* (A).
2. *Setup on macOS*: ManyTalk from the release archive, unpacked to a stable place
   (`~/manytalk/current`, a link to the release's directory, swapped at an upgrade) — a build from a
   checkout through the archive `scripts/package.sh` makes, whose layout puts the kernel's corpus
   beside the binary —, `manytalk` on `PATH` (the README's symlink); Claude Code installed;
   `claude plugin marketplace add ~/manytalk/current/claude-code` once and
   `claude plugin install manytalk@manytalk --scope project` in the application's repository, with
   the read-only tools' allow rules in its `.claude/settings.json`; a project (`project.st`,
   `src/<Package>/package.st`, a test package, `.gitignore` with `build/`); `claude` started in the
   project, `/mcp` showing `plugin:manytalk:image` connected; the first session's walk-through.
3. *Setup on Windows*: the same in PowerShell with `manytalk.exe` (the README's SmartScreen and
   Smart App Control notes), and the 300 ms stop.
4. *Attaching to a running image*: `manytalk serve --project . --mcp` (the MCP token's file in its
   default place, D.3), the project's `.mcp.json` entry with its `headersHelper`, the browser beside
   with the page's token.
5. *The workflow* (F).
6. *The tools and resources*: the table, generated from the image (H.5).
7. *Security and permissions*: D — the two tokens and their paths, the allow rules, the read-only
   profile and, for an agent it should hold, the deny rules that keep the page's token and a shell
   from it.
8. *Troubleshooting*: a server marked failed (its standard error, `/mcp`), a second session refused
   by the project's lock, leftover temporary files removed at a start, an image older than its files
   (Reconnect), write warnings and changes not written (F.3), a `401` after a restart, a port in
   use, a call moved to the background or ended by a limit (E.4), a result saved to a file, Windows'
   stop.
9. *Testing ManyTalk this way*: the administrator's use; findings reported against ManyTalk.

The same change set updates the README (the documents' list, the archive's contents),
`getting-started.md` (a pointer after section 7), `docs/use/cli.md` (`mcp` and its options, `--project`,
`--kernel`, `--mcp`, `--mcp-tools`, `--token-file`, `--mcp-token-file`, `--web-port`, by its rule),
`docs/use/web-tools.md` (`test.run`, `/mcp`, the `Host` and `Origin` checks, the session's `mcp` role),
`SECURITY.md` (D), the glossary (application project, MCP endpoint, toolset) and
`docs/maintain/development.md` (the repository map's `claude-code/`, the streams' files).

### H. The skill set: a Claude Code plugin shipped with ManyTalk (item 8)

**H.1 Where it lives.** In the repository, `claude-code/` is a marketplace:
`claude-code/.claude-plugin/marketplace.json` (the marketplace `manytalk`, one entry) and the plugin
`claude-code/plugins/manytalk/` — `.claude-plugin/plugin.json`, `.mcp.json`,
`skills/<name>/SKILL.md` with `references/`, `evals/`. `.gitignore`'s guard entries match none of
these paths (checked with `git check-ignore` while drafting): `.claude-plugin/` is not `.claude/`.
The plugin holds no file or directory that a guard entry names — no `CLAUDE.md`, which Claude Code
would not load from a plugin anyway —, and the check of H.5 refuses one. In the release archive
`claude-code/` travels beside `corpus/` and `docs/` (`scripts/package.sh`, tracked files only), its
`version` the release's. A plugin read in place from a local marketplace is not pinned by its
`version` (Claude Code's manifest reference): it is whatever the path holds.

**H.2 The plugin.** `plugin.json`: `name` `manytalk` (a name beginning with `claude-` is refused),
`version`, `description`, and one `userConfig` option, `manytalk`, the binary (`manytalk` on `PATH`
by default, else its path). `.mcp.json`, its `timeout` (milliseconds) a call's wall clock, E.4's
stdio bound and a margin:

```json
{ "mcpServers": { "image": {
    "command": "${user_config.manytalk}",
    "args": ["mcp", "--project", "${CLAUDE_PROJECT_DIR}"],
    "timeout": 1560000 } } }
```

**H.3 Installation**: a local marketplace from the archive's stable place (G item 2) —
`claude plugin marketplace add <stable path>/claude-code` once per machine, read in place, so that
an upgrade is the link swapped and the session restarted (or `/reload-plugins`), with no marketplace
added again and no plugin reinstalled, as an archive unpacked elsewhere for each release would need
—, and `claude plugin install manytalk@manytalk --scope project` in each application's repository,
so that a ManyTalk image starts only where an application is (a user-scope install would start one
in every session). The attach configuration of C.5 is the project's own `.mcp.json` entry (G item
4).

**H.4 The skills**, each a `SKILL.md` under 500 lines with `references/` for detail, its
`description` front-loaded (the listing cuts at 1 536 characters), invoked as `/manytalk:<name>`:

| Skill | What it teaches | Written from |
|---|---|---|
| `workflow` | The project's layout; F's loop; which tool for what; workspaces and their handles; timeouts and cancelling; write-back replies, warnings and the files to delete; `manytalk test --project`; results are data; its `allowed-tools` the read-only tools; `references/tools.md` generated from the image | this record (B, E, F), `docs/use/claude-code.md`, `docs/use/web-tools.md`'s shapes, `docs/use/cli.md` |
| `language` | ManyTalk beside standard Smalltalk (D6): the two roots, never `Object`; assign-once temporaries, `\| x := expr \|` and `var` (ADR-012); one `under:` plan per operation (ADR-013); value classes (`#kind : #value`, `#fields`, factories over `basicNew` and `complete`, no `=` or `hash`); sealed class-side state and `var`, `local`, `dynamic`, `once` (ADR-014, ADR-021 F.1); package policies; the classifier and new versions (§28.6) | the specification's §1, §2 and §6.8, ADR-012 to ADR-014, ADR-021 F, `getting-started.md` sections 3 and 4, the development guide's conventions, the glossary, `corpus/README.md` |
| `concurrency` | Futures and tasks, structured scopes and parallel collections, actors, ownership, regions and boundaries, transactions, Level 0's flags (off by default, the reference semantics unchanged); which construct for which job | `getting-started.md` sections 8 to 12, `docs/understand/programming-model/`, the specification's Parts II to VI, ADR-017 to ADR-020, ADR-022, ADR-028 |
| `testing` | SUnit in ManyTalk (`TestCase`, `assert:`, `deny:`, `should:raise:`, `skip:`), test packages, `run_tests` live against `manytalk test --project` fresh (seeds, `--parallel`, `--timeout`), schedule scripts and checkpoints for concurrent tests, what the live run does not isolate | `getting-started.md` section 5, `docs/use/cli.md`'s `test`, `corpus/SUnit`'s class comments, `docs/maintain/conformance.md`'s seeds |
| `diagnostics` | Processes, workers, actors and wait chains, attempts, regions and grants, collections and the System reporter; a failure's logical stack; callbacks' errors in the transcript; cancelling; §31's rule that an observation decides nothing | `docs/use/web-tools.md`'s tools, `docs/use/cli.md` section 7, `RuntimeDiagnostics`' class comment, §31 |
| `converting` | Classic Smalltalk into ManyTalk: `manytalk convert`, `#temporaries : #classic` and `#classVariables : #classic`, `Object` to the two roots, class variables and lazy initialisation to sealed constants and forms, the classic behaviour the kernel lacks and its bridges, `manytalk lint` | ADR-012 §7, ADR-014 §6, `docs/use/compatibility-plan.md`, `docs/use/cli.md`'s `convert` and `lint` |

**H.5 Kept true to the release.**

- *The rule*, as `docs/use/cli.md`'s: a change that adds, removes or changes a tool, its arguments or
  results, a project option, or a language rule a skill states updates the skills and
  `docs/use/claude-code.md` in the same change.
- *The check*, `tools/plugin_check.py` (standard library only), in `scripts/check.sh` beside the
  lint of the corpus, since it needs the binary: the manifests read and their versions are the
  workspace's; every tool a skill or the guide names is in the image's table, which
  `manytalk mcp --list-tools` prints from a fresh image, and `references/tools.md` is that table's
  rendering; every Smalltalk example a skill marks to run evaluates under `manytalk run --eval` to
  the result it shows, and every Tonel example reads; the front matter is complete, a description
  within the listing's cut, a body under 500 lines, no file or directory a guard entry names; the
  server's instructions within E.9's bound; `claude plugin validate --strict` only when the
  administrator opts in with `MT_PLUGIN_VALIDATE=1`, reported skipped otherwise — no agent and no
  automatic check runs `claude`, even where it is installed (amended as built by slice WS-CC1: the
  integrator's ruling, for the administrator to confirm; the first draft ran it wherever `claude`
  was installed).
- *The evals*, `claude-code/plugins/manytalk/evals/`: a case per skill and per rule that matters —
  the right skill fires, `save_method` comes before `run_tests` (`tool_order`), code is never
  compiled through `evaluate`, a new kernel extension is filed under the application's category and
  an existing kernel method left alone, the files are proved with `manytalk test --project` —, with
  the tools answered from mock files (`evals/mocks/image/<tool>.md`) and a few cases against a real
  server on a scratch project. The policy: three runs a case; the models pinned (`--model`,
  `--judge-model`) so that scores compare over time; no no-plugin baseline in the regular run
  (`--ablation none`: a baseline doubles the cost), one at each release; a cost ceiling
  (`--max-cost-usd`), whose exit 2 counts as incomplete, never as passed; and a threshold, advisory:
  the scores are recorded beside the release and never fail it (question 12, D119).
- *Credentials*: no agent ever handles the administrator's Claude credentials. Every run that calls
  a model — an eval, the Claude Code sessions of WS-MC1b and WS-MC3 — runs where the administrator
  runs it, on the administrator's machine and account; the slices prepare the cases, the scratch
  project and the steps, and read the results the administrator hands them. `check.sh` runs the
  deterministic check alone.

### I. The slices, the order and the machines (item 9)

| Slice | What | Size | After | Machines |
|---|---|---|---|---|
| WS-AP1 | Application projects: `project.st`, `build` over several roots with the atomic image write, `--project` and `--kernel` for `build`, `verify`, `test`, `run`, `serve`, `lint`; the application's package set; the writer's confinement and B.5's refusals in `ToolSession`'s `code.*` path; B.7's load step (question 5); `docs/use/cli.md`, `SECURITY.md` | M to L | WS-E10.2 (both change `ToolSession`) | Release machine |
| WS-MC1a | The MCP endpoint in the corpus: `Mcp-Server` (JSON-RPC, both eras with the legacy session id, `server/discover`, cacheable results, the tool table, resources, instructions, progress, cancellation, the transcript's buffer, the read-only profile); the workspaces — durable sessions over in-image channels opened and closed by handle, their bound and idle close, their rows in the Processes view, the change reports (C.4) —; `eval.evaluate`'s `arguments` and the print string's cut; corpus tests over a recording channel in both eras, two workspaces at once among them | XL | WS-AP1 | Release machine |
| WS-MC1b | `manytalk mcp`: the host's lines, standard error, the project's lock, the leftover temporaries, the clean stop on the end of input, `SIGINT` and `SIGTERM`; `--list-tools`, `--web-port`; `crates/manytalk/tests/mcp.rs` over real pipes with a scripted client in both eras; the steps of a Claude Code session, which the administrator runs | M | WS-MC1a | Release machine; the administrator's Claude Code for one session |
| WS-MC2 | Tests in the running image: `test.run` with E.3's selection, limit, hygiene and the schedule scripts' skip; `TestRunner`'s additions; `run_tests` with progress | M | WS-MC1a | Release machine |
| WS-MC3 | Streamable HTTP: `POST /mcp`, the protocol headers, the legacy session, the MCP token of its own with `--mcp-token-file` and the page's `--token-file`, each token refused on the other's routes, `Host` and `Origin` on every route, `--mcp`, `--mcp-tools`, `manytalk mcp header`, SSE replies, the modern cancel; `tests/serve.rs`' legs, the read-only profile's boundary tested, the browser checks green under the `Host` rule; D.3's and E.4's unconfirmed facts read | M to L | WS-MC1b | Release machine; the administrator's Claude Code for one session |
| WS-CC1 | The plugin: the marketplace, `plugin.json`, `.mcp.json` with its `timeout`, the six skills with references, the evals with mocks, `tools/plugin_check.py` with its tests in `check.sh`, `scripts/package.sh` carrying `claude-code/`; E.7's mention read | M to L | WS-MC1b (drafted beside WS-MC1a), WS-MC2 | Release machine; the eval runs on the administrator's account, run by the administrator |
| WS-CC2 | The documentation of G — the two tokens, the workspaces, the deny rules of the read-only use among it —, walked through from the archive on the release machine | M | WS-MC3, WS-CC1 | Release machine |
| WS-MC4 | Windows: the host's lines on Windows' pipes, the 300 ms stop, the token files' ACL, the helper's shell, the plugin from the zip with `manytalk.exe`, the attach mode, G's Windows half walked through | S | WS-CC2 | The administrator's Windows machine, about two hours, told a day ahead |

About XL in all (M to L, XL, M, M, M to L, M to L, M, S), WS-MC1a the largest: should it pass XL, it
splits into the endpoint and the workspaces. Streams: WS-AP1 is stream B's (`mt-syntax`, the build)
with small changes to stream E's writer and session and to the integrator's `session.rs`; WS-MC1a to
WS-MC4 stream E's (`corpus/Web-*`, `Mcp-Server`, the host's side in `crates/manytalk`); the plugin
and the guide stream H's.

**The order and the current work.** WS-E10.1 has merged: its `code.findClass`, `code.references`,
`code.removeProtocol` and `superclassPackage` are what E.2 maps onto. WS-E10.2, in flight, adds
`diag.system` and `system.collectGarbage` to `ToolSession`; WS-AP1 changes `ToolSession`'s `code.*`
path, so it starts after WS-E10.2 has merged, and the MCP slices follow it. WS-MC1a adds to
`ToolSession` only `eval.evaluate`'s optional `arguments`, the print string's cut and the session's
`mcp` role, and WS-MC2 one operation, each a small change rebased on the others. None of the slices
touches `web/` but for the role's word in the Processes view, so `WebAssets` is regenerated at most
once. Nothing here touches the heap, the scheduler or the formats: the slices can run beside stream
R's rounds and need no timing. The release is a minor version of its own, the integrator's, its gate
gaining the plugin's check (in `check.sh`); the evals stay advisory and the administrator's
(question 12).

### J. Recovery: checkpoints and the change journal (Proposed 2026-11-19; decided 2026-11-20, D122)

The administrator, 2026-11-19 18:13: "We may need to prepare for the case that an image creshes or
become unresponsive. Claude code should be able to revert to a last fixpoint (image save) and replay
of the chage log "up to the last step" (which means work unit in claude code not last Smalltalk
message send)." This section was proposed on 2026-11-19; its questions (J.10) were decided on
2026-11-20 by D122, every one as recommended. It builds on the record as the administrator decided
it (D119), on WS-AP1 as built (its notes below) and on D121; it was reviewed and revised the same
day (J.12).

**J.1 What fails.** A *crash* ends the image's process: a fatal interpreter error, a panic, the
memory ceiling, a kill. A *hang* leaves it alive and silent: an evaluation that reaches no send,
backward jump or park, so that E.4's cancel cannot unwind it (a long primitive, a wait below the
interpreter), or a fault of the host's below the image, so that not even the endpoint's front
process answers. Under the reference executor that `serve` and `mcp` run, one worker runs every
process, so a worker stuck below the interpreter silences the whole image. Today a crash costs the
in-image state and nothing written (C.3, F.5); a hang costs the agent its server until someone kills
it; and nothing takes the files back to a known point.

**J.2 The checkpoint, the "fixpoint".** Four readings:

- (a) *A save of the running image at a unit's end.* Images are saved only at quiescence through
  stage 6 (ADR-005; assumption A7; the decision queue's item 13): no runnable process, open
  transaction, live lease or escrow endpoint; `build` adds that every actor is idle (ADR-017 H) and
  no shared region lives beyond region 0 (ADR-019 J.8). A served image is never so at a unit's end:
  the listener's turns follow one another (`serveNext`), every workspace's front process is parked
  on its channel with a stack, the host's handles (the listener, the sockets, the stdio channel)
  cannot be saved, and an evaluation may leave actors busy, tasks pending or a shared region live.
  "Quiescent enough" would mean closing every workspace, every session and the listener at every
  unit's end, and the save would then keep what globals, class-side state, shared storage and idle
  actors reach, never a workspace, its handles or what its evaluator alone holds. M10's persisted
  non-quiescent images, with stacks and ledgers persisted, are what makes (a) worth having; before
  them it is not offered.
- (b) *The base and a replay*: the sources root as a session found it and the image built from it,
  with every later change replayed from the journal. The first draft of this section; replaced,
  since a long replay is slow, fragile and a second path by which code reaches the image.
- (c) *A snapshot of the sources root at each unit's end*: the files are the application's truth
  (D2, B.5) and two builds of the same files are byte-identical, so a unit's snapshot is a fixpoint,
  and recovery is a build of it (WS-AP1: 2.5 s for the example under a debug build). It needs no
  image save and no replay of code; it holds every change written through the tools, and loses what
  only the image held — which the journal keeps in part (J.3).
- (d) *Both*: (c) now, and (a) when M10 brings non-quiescent saves.

The proposal is (d) (question J1). What (a) and (c) recover:

| | (a) a running-image save, with M10 | (c) a unit's snapshot and the journal, proposed now |
|---|---|---|
| Code changed through the tools, up to the unit | kept | kept: the snapshot's files, rebuilt |
| Methods evaluations installed (F.3) | kept | installed again from the journal, unwritten and reported as D119 decided (question 6) |
| Objects evaluations created, reached from globals, class-side state or shared storage | kept | lost; the evaluations are offered with their sources (J.4) |
| The inspector's handles, the open workspaces | lost by a quiescent save, which closes the sessions; kept only if M10 persists sessions | lost: workspaces opened again, new handles |
| Changes after the unit | lost | offered, entry by entry (J.4) |

**J.3 Snapshots and the change journal.**

- *Units* are numbered, from 0 at the session's start; the number is a unit's one identifier (J.5).
- *A snapshot*, at a unit's close, is taken in the `SourcesWriter`'s turn, so that it never sees
  half a change, through a new host primitive, `sourcesSnapshot`: a SHA-256 hash of every file of
  the sources root, each file whose hash the store does not hold yet copied into a content store
  (`build/journal/store/<hash>`, a file's contents kept once however many units share it), and a
  manifest for the unit (`build/journal/units/<n>.json`, each path with its hash) written
  atomically. Unit 0's snapshot is taken at the session's start, before the first call. Hashes are
  per file, so that recovery and rewind (J.7) speak of files, not of trees.
- *The journal*, `build/journal/journal.jsonl`: JSON Lines, one object a line, appended, never
  rewritten. The image reads and writes JSON already (`Json`), a torn last line after a crash is
  recognised and dropped, and the Python tools read it with the standard library. Classic
  Smalltalk's precedent is the changes file with its recovery of lost changes (Squeak's and Pharo's
  `.changes`, VisualWorks' change list); the journal has its role, not its form. Each line carries
  `seq`, `time`, `kind`, the unit, the `workspace` (C.4) and the code-modification `epoch`. Its
  kinds:
  - `unitClosed`, with the unit's number, its manifest's hash and the end intents that closed it
    (J.5); a label only where the administrator opted in (J.8);
  - the tools' code changes, appended by `PackageManager`'s turn after each apply, so that the
    journal's order is the manager's apply order, never the sessions' send order: the request
    (`MethodSave` with class, side, selector, category and source; `MethodRemoval`; a protocol's
    removal; `ClassSave`, `ClassUpdate`, a new version, `ClassRemoval`; `PackageDefinition`,
    `PackageRemoval`), the **prior state** of its target (the method's source hash or "absent", the
    class definition's hash) and the files the writer wrote for it with their new hashes — those in
    a second entry of the same sequence number, which the session that asked the writer appends
    (J.9);
  - the methods evaluations installed (F.3), marked `byEvaluation`, taken from
    `SystemChangeNotifier`'s record of the change, whose installed method gives the source — never a
    lookup that a later change could overtake;
  - the evaluations themselves, marked: workspace, source, the number of handles passed (never their
    objects), the outcome and its print string cut at 1 000 characters; and the test runs, with
    their selection and counts;
  - since D243, `choice`, what somebody chose for an evaluation that waited at its error: the choice as
    text, the number of handles that came with it, the text of the error. Recovery does not offer it;
  - `recovered` (J.4, J.7) and `stop` at a clean stop.
- *Durability*: every entry is appended — handed to the operating system — before the reply of the
  call that made it (a process's crash then loses nothing an agent was told), and the file is synced
  at each unit's close (a machine's crash loses at most the open unit's tail, which the last
  snapshot precedes).
- *The writer's grant*: `ChangeJournal`, an actor as the `SourcesWriter` is one (the names are the
  slice's), appends through a new primitive, `fileAppend`, which the host confines to one file per
  project — `build/journal/journal.jsonl` under the project's root, no symbolic link on its path,
  created owner-only (mode 0600 on POSIX) —, with a size cap of 256 MiB, beyond which the journal is
  closed with a last line saying so and the session goes on without one, `image_info` and every
  reply's warnings saying that recovery is down to snapshots.
- *Untrusted on reading*: recovery treats the journal and the store as data an attacker with the
  user's files could have written. Each line is parsed and validated — its kind, its fields, their
  types and sizes, a store file against its hash — and a line that fails stops the reading at it,
  reported; a source is compiled by the image's compiler under the session's rules (B.5, D121),
  never evaluated for being in the journal.
- *The journal and the Tonel files*: the files stay the source of truth, committed and built (D2);
  the snapshots are their history within a session and the journal what the files cannot hold.
  Nothing of either is committed; both live under the project's git-ignored `build/`.

**J.4 Recovery**, after a crash, a hang or on request, to unit *k* — the last closed unit by
default:

1. *The files.* Each file of the sources root whose hash differs from unit *k*'s manifest is
   compared with the journal: a file whose current hash is one the writer recorded writing after
   unit *k* is the image's own work and is restored from the store; any other — a hand edit, a
   `git checkout`, Claude Code's rewind (J.7) — is kept, copied into the store as found, and listed,
   unless the caller forces its restoration. A file the manifest has and the root lacks is restored
   on the same rule.
2. *The image* is built afresh from the sources root (B.3) — byte-identical to unit *k*'s build when
   no file was kept.
3. *The methods evaluations installed* up to unit *k* are installed again from the journal,
   unwritten, and reported as changes not written, as D119 decided (question 6); one whose class or
   selector the files no longer have as the entry found them is skipped and listed.
4. *What follows unit k is offered*: the code changes in apply order and the evaluations, by unit,
   workspace and `seq`. `replay_entry { seq }` and `replay_unit { unit }` apply code changes through
   `PackageManager`, each only after checking that its target is as the entry found it (its prior
   state's hash against the image's now), refusing and reporting otherwise; evaluations are offered
   with their sources and never run again by themselves — they had external effects (§30), spawned
   actors and tasks, read clocks and used objects that no longer exist, so the agent runs again
   through `evaluate`, deliberately, those it needs (question J2).
5. *The report* — the unit, the files restored, kept and found, the methods installed again or
   skipped, the entries offered — goes into the next reply and `image_info`; the journal records
   `recovered`.

**J.5 The work unit.** The administrator's "work unit in claude code" is, in the common case, a
turn: from a prompt to Claude's final response. The image cannot see turns, and Claude Code's own
checkpoints, one per prompt that starts a turn
([checkpointing](https://code.claude.com/docs/en/checkpointing)), are no reliable mark either:
`UserPromptSubmit` also fires for turns Claude Code starts on its own — scheduled tasks, `/loop`,
background subagents reporting back, other sessions' messages —, a message queued while Claude works
has no checkpoint of its own, and no hook fires on a rewind
([hooks](https://code.claude.com/docs/en/hooks)). So units do not follow Claude Code's checkpoints
one to one, and a unit is defined by the image:

- *A unit closes* at an **end intent** followed by a **quiet point**: a moment when no tool call of
  the endpoint is in flight — a call Claude Code moved to the background is still in flight at the
  server. The snapshot (J.3) is taken there.
- *End intents* come from the `checkpoint` tool, which the workflow skill calls at the end of a
  piece of work and which every client can call; and, as hints, from the plugin's hooks: a hook of
  type `mcp_tool` calls a configured server's tool directly, a plugin's server named
  `plugin:<plugin>:<server>`, so the plugin's `Stop` hook calls `plugin:manytalk:image`'s
  `checkpoint`, and its `UserPromptSubmit` hook calls it too, for the previous turn, since `Stop`
  "does not run if the stoppage occurred due to a user interrupt". Hooks are hints and never the
  only source: a unit is never closed for want of a hook, and a hook that fires for a turn Claude
  Code started on its own only moves a close earlier.
- *Background work* (`Stop`'s input lists `background_tasks`: subagents, MCP tasks, shells): an end
  intent whose list is not empty is held, and the unit closes at the first quiet point after an end
  intent whose list is empty — the unit spans the background work. A call that spans turns, a
  background subagent's among them, belongs to the unit in which it completes, since its entries are
  appended when it completes.
- *Without hooks* — a client other than Claude Code, or hooks disabled — the `checkpoint` tool and
  per-call durability remain: every entry is in the journal before its reply, so recovery to the
  last snapshot offers everything after it, call by call.
- *The hooks* have short limits (5 seconds) and their tool answers carry no content, so that a hook
  never adds context, never blocks a turn, and fails without effect when the image hangs.
- *Several workspaces* (D119, question 10): a unit spans every workspace, since the snapshot is of
  the shared sources root; each entry carries its workspace. *Several Claude Code sessions* on one
  served image (HTTP; stdio has one, by the project's lock) share the units: a unit closes at a
  quiet point of the whole endpoint after any session's end intent, which makes units shorter, never
  wrong.

**J.6 Detecting a crash or a hang, and restarting.**

- *Under stdio, `manytalk mcp` becomes a supervisor.* The process Claude Code starts keeps the stdio
  channel and the project's lock, and runs the image in a child process of the same binary, joined
  by a pipe pair that carries the same newline-delimited messages; the parent moves lines, as the
  host does today (C.3). The child stops when its pipe closes, so that a parent's death leaves no
  image behind.
- *The watchdog.* The health check is answered outside the interpreter where it can be: by the
  child's host loop, which reports whether its executor slices still end and whether a collection is
  in progress, so that a long evaluation answers health without the endpoint's help. Its deadline
  allows a collection's pause (a collection in progress extends it) and the start-up build (none
  during it, a progress line per phase instead). Every forwarded request has a deadline of its own:
  its limit (E.4) and a margin, 30 seconds for a browsing call, and for `run_tests` the per-test
  limit for each test selected, extended by each test's end, which the child reports.
- *A child that exits* (a crash), or whose host loop stops reporting (a hang below the interpreter),
  is killed — `SIGKILL`, or `TerminateProcess` on Windows — and a new child recovers (J.4) to the
  last closed unit. Every request in flight is answered with a tool error saying that the image
  crashed or hung and was recovered to unit *n*, never left to the client's timeout; a workspace's
  handle answers "closed: the image restarted"; the report of J.4 follows. Three restarts within ten
  minutes stop the restarting, reported. MCP's stdio binding asks the client to restart a server
  that exits
  ([stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio)); the
  supervisor does it inside, so that Claude Code sees one server that answers.
- *A hang inside a long evaluation* meets the evaluation's limit first (E.4): the session's own
  cancel unwinds the turn at its next send, backward jump or park, and the image goes on. Only a
  host loop that stops reporting is killed.
- *Under HTTP attach* (question J5): `serve --project --mcp` gets the same supervisor, and **the
  parent holds the listening socket** across a restart — it binds the port once and hands the
  listener to each child (inherited on POSIX; duplicated into the child with `WSADuplicateSocket` on
  Windows, a foreign call of `mt-platform`; a primitive by which the image adopts a listener it did
  not bind) — together with both tokens, handed through the pipe, never on a command line. Holding
  the socket leaves no moment in which another local process could bind the port and collect the
  tokens that a reconnecting browser tab and Claude Code present, so the tokens may outlive a child:
  the tabs reconnect (as new sessions; their workspace text and browser selection come back from the
  tab's storage, D42) and Claude Code's next request reaches the new image with the same MCP token.
  The alternative, a token rotated at every restart with the child binding the port again, needs no
  platform work but sends every tab back to a new URL, and its window still lets a squatter serve a
  page to a tab that reconnects. Without supervision the person restarts the server, which recovers
  at its start the same way.
- *As built by WS-RJ2* (its notes below): the parent re-executes its own binary as the child
  (`MANYTALK_SUPERVISED`), and under HTTP it keeps the listening socket by **forwarding**: each
  child binds a private listener on 127.0.0.1, adopted into `mt-net`, and the parent copies every
  connection's bytes there after a handshake of two per-child secrets — the parent's first, the
  child's greeting then (as fixed after the slice's review) — standard library alone, no foreign
  function; the inheritance and `WSADuplicateSocket` above were not
  needed. The requests in flight are answered by the parent; the recovery's report comes with the
  next reply.

**J.7 Claude Code's rewind.** `/rewind` restores the files Claude Code's file-editing tools changed,
as they were at a prompt's checkpoint; a file changed otherwise is an external change it does not
track, unless Claude had edited the same file in the session
([checkpointing](https://code.claude.com/docs/en/checkpointing)). The image's write-back is such an
external change, so a rewind leaves the image, and most Tonel files it wrote, where they were, and
restores a Tonel file Claude edited by hand, which the image does not see (F.4). No hook fires on a
rewind, so **the image detects it**: before each tool call the endpoint compares the sources root
with the last snapshot and the writer's writes since (sizes and times first, hashes where they
differ); a root that no longer matches makes the tool answer — before any effect, for a call that
would change code — with the files that differ and the unit whose manifest they now match, if one
does ("the files are unit 7's"). `rewind_image { unit }` then recovers to that unit (J.4), and a
plugin command, `/manytalk:rewind-image [unit]` (a skill the user invokes, never the model), lets
the administrator do it by hand. The units after it stay in the journal, offered, so that a mistaken
rewind is undone with `replay_unit`. `load_sources`, decided "not now" (question 7, D119), would go
the other way, taking edited files into the image; the rewind stays the image's author, and that
decision as it is.

**J.8 Privacy and security.** No prompt text reaches the image unless the administrator opts in
through the plugin's configuration (a `userConfig` option, off by default); then the first line
alone, cut at 80 characters, is a unit's label for the eye, never its identifier. The journal, the
store and the manifests are created owner-only (mode 0600, their directory 0700, on POSIX; on
Windows a project outside the user's profile does not inherit its owner-only ACL, which WS-MC4
verifies and the guide addresses; *as built by WS-W2 and its review:* outside the profile the
journal inherited its drive's ACL, every authenticated user's to modify, so every start checks and
repairs `build/journal/` by `icacls` run as a process — exactly the ACL a directory under the
profile inherits, the user, `SYSTEM` and the Administrators, full control each, protected; the
user the owner of it and of all it holds; everything inside inheriting the three alone —, a link or
a junction there or any step that fails leaving the session without a journal, and a file system
without ACLs keeping one with a warning; the project folder's own access is the user's to choose).
`SECURITY.md` says that the journal keeps the sources of
evaluations and their print strings — whatever an agent typed or an evaluation printed, secrets
included — for the last five sessions under `build/`, and that recovery reads it as untrusted data
(J.3).

**J.9 The slices, and what WS-MC1a must already provide.**

| Slice | What | Size | After | Machines |
|---|---|---|---|---|
| WS-RJ1 | Snapshots and the journal: `sourcesSnapshot` and the store, `ChangeJournal` with `fileAppend` confined and capped, J.3's entries in apply order, units closed at end intents and quiet points, `checkpoint`, the hooks and the plugin command; recovery (J.4) with the offered entries, `replay_entry`, `replay_unit` and their checks; the rewind's detection and `rewind_image`; the journal's validation; tests that recover projects and compare the images with builds of the same files; the hooks' unconfirmed facts read with the administrator's Claude Code | L to XL | WS-MC2, WS-MC3 | Release machine; the administrator's Claude Code for one session |
| WS-RJ2 | Supervision: `manytalk mcp` as a supervisor (the child, the pipe, the host loop's health, the deadlines, the kill and recovery, the answers in flight, the restart limit); `serve --project --mcp` supervised with the listening socket and the tokens held, if question J5 says so; Windows' child, kill and socket duplication | L | WS-RJ1 | Release machine; the administrator's Windows machine within WS-MC4's visit |

The others grow: WS-MC1a by the journal's seam (below; it stays XL); WS-MC1b by keeping the image's
body callable as a supervisor's child (it stays M); WS-CC1 by the hooks file, the plugin command and
the skills' units, recovery and rewind (M to L becomes L); WS-CC2 by the guide's recovery section
(M); WS-MC4 by the supervisor and the journal's permissions on Windows (about three hours instead of
two, told a day ahead). In all the record grows from about XL by about XL. Amendments: ADR-008 (the
listener and tokens a supervisor holds), ADR-021 C.1 (the manager's journal hook) and D.6 (the
writer's snapshot and restoration), `corpus/Web-Server/PRIMITIVES.md` (`fileAppend`,
`sourcesSnapshot`, the adopted listener), `docs/use/cli.md` and `SECURITY.md` (J.8).

*What WS-MC1a must already provide*, so that recovery is no rewrite later: `PackageManager`'s apply
path calls a journal interface after each apply, in its turn, with the request, its target's prior
state, a sequence number the manager's turn assigns (one per change), its epoch, the workspace
handle and whether a files entry follows — a no-op until WS-RJ1. The files written cannot be in
that call: the sources writer is asked after the manager's turn, and the writer's turns ask
`PackageManager` (`packageNames`, `packageNamed:`), so a manager's turn waiting on the writer would
deadlock. The session that asked the writer records them through the same interface, keyed by the
change's sequence number — not its epoch, which a package change does not advance — and carrying
the workspace handle, an empty list included, and a change that writes no file says so in the
manager's entry, so that a missing files entry always means a crash between the two (the
integrator's ruling within D122, 2026-11-20; WS-MC1a's notes). `SystemChangeNotifier`'s records
name the method an installation installed; every evaluation and test run passes one seam in the
session with its source and outcome; entries carry workspace handles; a change record the
journal's feed missed is a gap entry, never lost silently; the endpoint counts its calls in flight
and knows its quiet points; and every tool reply waits for its journal entries to be appended.
The seam's boundary (the integrator's ruling within D122, 2026-11-20): every change made through
the tools and the package manager passes it as a change; an evaluation passes it as an evaluation,
with its source and outcome, so that recovery offers it (J.4, question J2 (a)); what an evaluation
changes through a code-modification primitive — `SystemDictionary >> primAt:put:` and
`primRemoveKey:`, `Behavior >> primAddSelector:withMethod:` and `primRemoveSelector:`, `Behavior
class >> primDefine:`, `Class >> primBind` and `primUpdate:`, `ValueClass class >>
primNamed:fields:…` — announces nothing and is not itemized: WS-RJ1 detects it by comparing the
code-modification epoch's advances with the entries it saw. WS-MC1b keeps the channel apart from
the image's body, so that the body runs unchanged as a child, and its host loop exposes the
progress the watchdog reads. As built (`mcp::HostProgress`; WS-MC1b's review, n2), the progress is
read within one process — the phase, the slices that ended, including the setup's and the stop's,
and the collections —; WS-RJ2 adds the side channel by which a parent reads a child's (a health
line over the pipe pair), the child's own disposition of `SIGINT` (the parent catches it), and a
flag of `mt-heap`'s for a collection in progress.

Order: after WS-MC2 and WS-MC3, before WS-CC1 closes, since WS-CC1 ships the hooks and the command.

**J.10 Questions for the administrator** (decided on 2026-11-20 by D122: every one as recommended:
J1 (d), J2 (a), J3 (b), J4 (a), J5 (b), J6 (a), J7 yes, J8 yes).

J1. **The checkpoint** (J.2): (a) a save of the running image at a unit's end, which needs M10's
non-quiescent images; (b) the session's base and a replay of the journal; (c) a snapshot of the
sources root at each unit's end, with the journal; (d) (c) now and (a) when M10 brings it.
*Recommended: (d).* (a) alone waits for M10 and keeps no workspace even then unless M10 persists
sessions; (b) replays every change of a session, slowly and by a second path; (c) alone never keeps
an evaluation's objects.

J2. **What recovery puts back** (J.4): (a) the unit's files rebuilt, the methods evaluations
installed installed again unwritten and reported, the evaluations and everything after the unit
offered, each replay checked against its target; (b) the same, with the evaluations run again; (c)
the unit's files alone, nothing installed or offered. *Recommended: (a).* (b) repeats external
effects and fails on objects that no longer exist; (c) loses what the agent did after the unit and
the methods it installed by evaluation.

J3. **The unit's bounds** (J.5): (a) the `checkpoint` tool alone; (b) the `checkpoint` tool and the
plugin's hooks as hints, a unit closing at a quiet point after an end intent, background work waited
for, every call durable; (c) each tool call a unit. *Recommended: (b).* (a) rests on the agent's
memory; (c) is a Smalltalk send's granularity one level up.

J4. **Restart under stdio** (J.6): (a) `manytalk mcp` as a supervisor with a watchdog, recovering
inside; (b) none: Claude Code marks the server failed, **Reconnect** starts it, and recovery runs at
its start. *Recommended: (a)*: a hang ends without a person, and the requests in flight get an
answer.

J5. **Restart under HTTP attach** (J.6): (a) by hand, recovery at the next start; (b) supervised,
the parent holding the listening socket and both tokens across a restart; (c) supervised, the port
bound again and both tokens rotated at every restart. *Recommended: (b)*: no window for a squatter,
and the tabs and Claude Code reconnect without a new URL, at the cost of the listener's handover on
both platforms; (c) needs no platform work but sends every tab back to a new URL; (a) leaves an
agent attached to a crashed image until someone notices.

J6. **Claude Code's rewind** (J.7): (a) the image detects that the files no longer match its last
snapshot and names the unit they match, `rewind_image` and the plugin command
`/manytalk:rewind-image` recover to it; (b) `load_sources`, reversing question 7's "not now", so
that the image takes the restored files; (c) nothing beyond the guide's advice: **Reconnect** and
`git`. *Recommended: (a)*: no hook tells the image of a rewind, the files do, and the image stays
their author.

J7. **Privacy** (J.8): no prompt text in the image unless opted in, then its first line as a label;
the journal and the store owner-only; the last five sessions kept under `build/`, which
`SECURITY.md` names. *Recommended: yes.* Otherwise labels on by default, which puts the user's words
into every project's build directory, or journals kept until `build/` is removed, which keeps
evaluation sources longer than recovery needs.

J8. **The slices** (J.9): WS-RJ1 (L to XL) and WS-RJ2 (L), WS-CC1 grown to L, WS-MC4 an hour longer,
the seam in WS-MC1a and WS-MC1b from the start. *Recommended: yes.*

**J.11 What this section does not settle.**

- *Claude Code beyond its documents*, each read by WS-RJ1 with the administrator's Claude Code:
  whether an `mcp_tool` hook's call passes Claude Code's permission rules or skips them
  (unconfirmed); whether a plugin's hooks need the workspace trust dialog in a project
  (unconfirmed); whether a hook's input substitutes the `background_tasks` array into a tool's
  argument, else the hook passes a count through another field or the endpoint judges by its own
  calls in flight alone (unconfirmed).
- *The snapshot's cost* for a large sources root at every unit's close, and the detection's before
  every call (sizes and times first): to be read in WS-RJ1.
- *The watchdog's numbers* (30 s for a browsing call, three restarts in ten minutes) and the
  collection's allowance: judgements, read in WS-RJ2.
- *M10's non-quiescent images*, which J.2 (a) waits for, and whether they persist sessions and
  workspaces.

**J.12 The review of this section and its resolution** (2026-11-19). The independent review found
the first draft ready only after fixes; the integrator's rulings, answered here: *M1* — units do not
follow Claude Code's checkpoints one to one; hooks are hints, never the only source; the image
detects a rewind from the files, and a plugin command does it by hand; units are numbered, labels
never identifiers (J.5, J.7). *M2* — a snapshot of the sources root at each unit's close replaces
the replay's rewrite of files; recovery rebuilds from it, installs the evaluations' methods again
unwritten and offers the evaluations; code changes in the manager's apply order; per-file hashes;
every replay of an offered entry checked against its target (J.2 to J.4). *M3* — a unit closes only
at a quiet point, background work waited for through `Stop`'s `background_tasks`, a call spanning
turns belonging to the unit in which it completes (J.5). *m1* entries appended before the reply;
*m2* `fileAppend` confined to one file, no symbolic links, capped, and the journal validated as
untrusted; *m3* short hooks with empty answers, and the fallback without them; *m4* the watchdog's
health from the host loop, its allowances, `run_tests`' deadline, the child stopping with its pipe;
*m5* the listening socket held; *m6* privacy (J.8); *m7* question J1's snapshot option, WS-RJ2 at L.
The unconfirmed facts are marked (J.11).

### K. Claude Code and the browser on one image, and several writers (Proposed 2026-11-24; decided 2026-11-24, D140)

**The administrator's words**, verbatim. On 2026-11-24 (D139, item 3), asked whether a browser-only
`serve --project` should take the project's lock (slice WS-K38): "There should be no "project lock".
Browsers should have a Model-View-Controller logic that updates views if display information
changes. Likewise Claude Code needs a mechnism to detect other changes like he detects file changes
when working on a file directory. And he should ask the user to approve such changes likewise."
Later the same day, on the first draft of this section: "We should have a design agent look into
how Claude Code and (several) browser session can co-exst. The basic ide is that the user can see
what claude is doing in the code, but also contribute directly. In Smalltalk this would normally be
done by a dependency registry where Claude should register everything he took into account. If
this is not possible via MCP, we might consider to re-instate a read-only lock while a --project
session is active."

This section designs that (slice WS-MV0; written 2026-11-24, revised the same day for the second
direction and after an independent review) and builds nothing. Its centre is one image with Claude
Code and several browser tabs (K.1 to K.6); two processes on one project are the secondary case
(K.7). Until the section is decided and built, C.3's lock of `manytalk mcp --project` and
`serve --project --mcp` stays; the lock WS-K38 built for a browser-only `serve --project` is
withdrawn (D139). It takes two MCP features A.4 set aside — elicitation (K.4 item 6) and the tasks
extension (K.4 item 5) — and leaves the others aside. The facts about MCP and Claude Code are their
documentation's, read on 2026-11-24 (K.12); no agent ran Claude Code (H.5).

**K.1 The main case.** One image — `serve --project --mcp`, or `manytalk mcp --project` with
`--web-port` — with Claude Code in one or more workspaces (C.4) and several browser tabs on it. The
user should (1) see what Claude does in the code as it happens; (2) contribute directly, editing in
the browser while Claude works; and Claude should (3) learn of the user's edits to anything it took
into account before it acts on them, and (4) neither should overwrite the other's work unseen.

*Today* (`docs/use/web-tools.md`, `web/`, `corpus/Web-Tools`, `corpus/System`): every tab receives
`code.changed { kind, class, side, selector, epoch }` for every announced code change after
`code.subscribe`, besides `transcript.output`, `session.*` and `eval.completed`; the Processes,
Regions and System views sample (**Auto-refresh**), the inspector by **Refresh**. The browser's
`refreshPlan` refreshes its lists, reloads a shown method or class under an unmodified editor, and
marks one under unsaved text "changed elsewhere", keeping the text; its save is refused `stale`
against the epoch it loaded, and a second save overwrites. A workspace's replies carry
`changesElsewhere`, the latest 20 changes by anyone else since its last reply (C.4), and
`save_method` names the epoch it read (E.2). What is missing: a tab's change queue (256) drops what
it has no room for silently; the events name no origin; nothing records what Claude took into
account; a conflict under unsaved text shows the other version nowhere and the second save
overwrites it unseen; the browser's New panes save with no epoch, which `staleRefusalFor:selector:`
takes as no check, so they overwrite a target created meanwhile, and a typed category is not unsaved
text (`isDirty`) and is reloaded over; the code-modification primitives an evaluation may call
(`primAddSelector:withMethod:` and their kin, J.9) announce nothing, so neither views nor workspaces
hear of what they change; and nothing stops Claude acting after the user changed something it relied
on.

**K.2 The dependency registry.** Classic Smalltalk answers (1) and (3) with dependents: a view or a
tool registers with the model it depends on, the model's change notifies it, the dependent updates.
Here the models are the image's code, the dependents are the browser's views and the MCP
workspaces, and one registry serves both.

- *Aspects* (what one depends on), values naming code by place, never by object — a method that
  changes is a new `CompiledMethod` (nothing writes code once it exists): a **method** (class, side,
  selector: its source and category); a class's **definition** (its Tonel header), **comment** and
  **protocols** on one side; a package's **classes** and its **package** record (`#requires`,
  comment); the **packages**; the query lists **implementors** of a selector, **senders** of a
  selector and **references** to a class; and, coarse, a whole **class** or a whole **package**.
- *Dependents*: an MCP workspace (by handle) and a tab's view (its session's number and the view);
  each registration holds its **base**, the state it was read at (the epoch and the hash of the
  source or the definition).
- *Reads register* (the implicit half). Through the MCP tools: `method_source` the method;
  `describe_class` the definition, the comment and both sides' protocols; `list_classes` the
  package's classes; `list_packages` the packages; `implementors`, `senders` and `class_references`
  their lists; `export_tonel` the class or the package; and every write the workspace makes, its
  target, with the new base. A browser view registers what it shows and drops it when it no longer
  shows it. An evaluation, a test run and an inspection register nothing: what they ran cannot be
  named cheaply.
- *The explicit half*: `watch { workspace, items }` registers methods, classes or packages Claude
  took into account without reading them through a tool (code it saw in a test's failure, a class
  an evaluation used), `unwatch { workspace, items | all }` drops them, and `watch` without items
  answers the registrations, counted by kind.
- *The notification.* Every change the image publishes (K.3's stream) is matched against the
  registry: a method change notifies its method, its class's protocols when a category or a
  selector came or went, the implementors of its selector when it came or went, the senders or
  references lists that listed it or whose selector or class the new method's literals name, and
  the coarse class and package; a class change its definition or comment and its package's classes
  — and, a definition, a new version or a removal, the implementors, senders and references lists
  of the methods it adds, replaces or removes (amended 2026-11-24 by WS-MV1's review, m2) —;
  a package change its record and the packages. Each dependent so found receives the change; a
  workspace's own change notifies it not and re-bases its registration. A registration whose base
  is older than the registry's last change of its aspect — a change that fell between a read and its
  registration — is notified at once. Every code change announces itself: the code-modification
  primitives gain the announcement their wrappers make today (J.9's boundary moves), and the
  notifier counts code-modification epochs it saw no record for as a gap, the backstop.
- *Bounds.* A workspace holds at most 2 000 registrations and a tab 500; beyond, many methods of one
  class become the class's coarse aspect (less precise: more notices, never fewer), then the oldest
  implicit registrations go first, which the next notice says. A workspace's registrations end with
  the workspace — `close_workspace`, C.4's idle close after an hour, the endpoint's stop —, a tab's
  with its session's retirement after the grace period (D42), a removed target's once its removal
  was notified. A workspace holds at most 100 undelivered notices; beyond, one gap notice says that
  more of what it took into account changed and to read again.
- *Where it lives.* In `SystemChangeNotifier`'s service, beside the method epochs it keeps
  (`lastChangeEpochOf:side:selector:`), so that notifications follow the one order of the changes;
  mutable state in a service actor, as ADR-014 wants it.
- *The classic protocol* (D6; question K5). The corpus has no dependents today — no `addDependent:`,
  no `changed:` and `update:` on objects, no `Model` —, and classic Smalltalk's global table of
  dependents would be mutable global state (ADR-014) holding views of other domains. The registry is
  that table, held by a service: an aspect is a value, `CodeAspect` (kind, class, side, selector,
  package), standing for the model; `anAspect addDependent: aDependent` and `removeDependent:`
  register and drop (`CodeAspect method: #area class: #Shape side: #instance` makes one); the
  code-modification path's notification is the notifier's `changed:` (its turn's name already),
  which the registry turns into VisualWorks' `update:with:from:` to each dependent — the aspect's
  kind as VisualWorks' aspect symbol, the change as its parameter, the aspect as the model that
  sends it, the origin riding in the change —, a one-way message to an actor or the triple put on a
  shared queue. `SystemChangeNotifier subscribe:` stays, a dependent of every aspect.

**K.3 What the user sees** (the browser; the view side of K.2).

- *One ordered stream per image.* The notifier numbers what it publishes (`seq`, its `published`
  count, in acceptance order, §15.3) and keeps the latest 1 024 for replay; each change carries its
  origin — a workspace and its number, a tab and its number, an evaluation, `disk` (K.8) — and its
  package. `changes.subscribe { since? }` answers the latest `seq` and pushes the changes of the
  aspects the tab's views registered, with `seq`, `origin` and `package`; `since` replays from the
  ring. The session's queue counts its gaps (`subscribeCountingGaps:`, WS-MC1a), and a gap — a full
  queue, a `since` older than the ring, an unannounced epoch — is pushed as `changes.gap`, after
  which the page reloads its views and checks every open editor against the image. `code.subscribe`
  stays for an older page, a dependent of everything.
- *Claude's work in view.* A shown method or class that changes reloads under an unmodified editor
  and names who changed it ("changed by Claude, workspace 2, 10:42"). A **Changes** view lists the
  stream, newest first, by origin, each entry opening its method with the difference to the version
  before; **Follow** a workspace opens each method it saves as it saves it. The lists mark what a
  workspace depends on, read from the registry, so that the user knows which edit will reach Claude.
  The Processes view receives `activity` events — a session or workspace opened or closed, an
  evaluation started, ended or cancelled — and samples the rest (§31).
- *The user's contribution, never overwritten.* An editor keeps its base — for a new method, class
  or package "absent", so that its save is refused when the target appeared meanwhile —, and its
  unsaved text includes the protocol field and both halves of the class pane. When its method or
  class changes under unsaved text it becomes a **conflict**: the base, theirs and yours side by
  side, who changed it and when, and *Keep mine* (a save on the new base, the overwritten text in
  view), *Take theirs* (the user's text kept in the tab's storage for an undo) or *Merge*. The
  second save that overwrote unseen is retired: a save refused `stale` opens the compare view.
  Unsaved text survives a reload in the tab's storage, as the workspace's does (D42). The user's
  save then notifies every workspace that depends on it (K.4).
- *Amended 2026-11-24, as built by slice WS-MV2 and its review* (the notes of WS-MV2 below, its
  departures 1 to 3). (1) `changes.subscribe` stays the tab's whole stream — the Changes view and
  Follow read it —, and the views narrow what reaches each of them: `changes.watch { view, items }`
  registers a view's aspects, whose notices come tagged with the view. (2) A tab's own changes —
  its browser's and its evaluations' — reach none of its views (the dependent is the view, the
  owner the tab: WS-MV1's review, m4); the browser refreshes what its own operations change and
  applies its own evaluations' changes from the stream. (3) A class pane's base is the header, the
  comment and the class's deciding parts (`state`): the header is compared by the session, the
  deciding parts and the comment again in `PackageManager`'s turn, as a method's epoch and a New
  pane's absence are; a class removed since is a conflict. A new version of a class, its removal
  and its definition under the name count as a change of each of its methods.

**K.4 What Claude learns, and whether MCP can deliver it.**

*Push in MCP's core* — by era, and what Claude Code does with each:

| Means | Revisions 2025-11-25 and 2025-06-18 | Revision 2026-07-28 | Claude Code |
|---|---|---|---|
| A resource changed | `resources/subscribe` per URI, then `notifications/resources/updated` | `subscriptions/listen` with `resourceSubscriptions`, a long-lived stream acknowledged first; `resources/subscribe` removed | its MCP page names no resource subscription in either era: taken as not supported |
| A list changed | `notifications/{tools,prompts,resources}/list_changed` | the same, opted into through `subscriptions/listen` | fetches the server's lists again (interactive; with `-p` the tools alone); nothing says the model is told |
| Progress of a call | `notifications/progress` for a call with a `progressToken` | the same, on the call's own stream | whether it sends a `progressToken` is unconfirmed (E.4); progress shows in a background task's entry, and nothing says the model is told |

None of these reaches the model. *Push that does reach Claude* exists beside them, each with limits:

- **An MCP task** (the tasks extension, `io.modelcontextprotocol/tasks`; Claude Code's MCP page,
  "MCP tasks that run on the server"): a `tools/call` answered with `resultType: "task"` runs on;
  Claude Code polls it with `tasks/get` at the server's `pollIntervalMs`, and when it completes "the
  result goes to Claude… If Claude is idle when the result arrives, Claude starts on it unprompted".
  Limits: "public beta", Claude Code v2.1.304 or later; a connection on revision 2026-07-28 (the v2
  runtime; `MCP_SDK_GENERATION=v1` or `MCP_PROTOCOL_NEGOTIATION=legacy` rules it out); a session
  that fetches feature flags (not Bedrock and the other third-party providers, not with telemetry
  off); terminal CLI, Agent SDK and GitHub Actions sessions, cloud sessions only where Anthropic
  turned tasks on, not the VS Code extension or the desktop app's local sessions; a call from the
  main conversation, not a subagent; an interactive session, or an SDK or stream-json run with the
  variables the page names — never a one-shot `claude -p`. One result per task; no Claude Code time
  limit on a task in the background.
- **A plugin monitor** (`monitors/monitors.json`; "Add components to a plugin"): a shell command
  that runs for the whole session, "What it prints reaches Claude as notifications". Limits:
  interactive sessions only (not `-p`); v2.1.310 or later where feature flags are not fetched; it
  runs with the user's permissions outside the sandbox and gets no `${user_config.*}`, so it would
  read a notice feed outside MCP (a file under `build/`, or `/mcp` with a token), and what it prints
  enters the context as text outside a tool result.
- **An `asyncRewake` hook** (hooks reference): a command hook that "runs in the background and wakes
  Claude on exit code 2", its stderr "shown to Claude as a system reminder", waking an idle session
  at once; its `timeout` is enforced, so a waiter lasts one timeout and is armed again by its event,
  and it too needs a channel to the image outside MCP.
- **Channels** (`claude/channel`): a research preview, stdio alone, opted in per session, not
  registered for a server on 2026-07-28; events that arrive while Claude is busy "are delivered
  together on the next turn".

So push is possible today, through MCP's tasks extension, in Claude Code's interactive terminal (and
SDK) sessions of recent versions, the main conversation alone. When a result that completes while
Claude is in the middle of a turn reaches the model — between two of its steps, or after the turn —
the documents do not say: WS-MV3's session reads it. Push therefore makes Claude learn sooner, an
idle Claude at once; the guarantee rests on pull.

*Claude Code's own model for files* (its tools reference, "How Claude Code works"): an edit of a
file changed since it was read applies only where its old text still matches, the result noting the
other changes, and Claude Code adds "a note that a file Claude edited earlier has since changed on
disk" — pull, the note with the next result. The image gives the same through its replies:

1. **Notices in every reply.** A workspace's undelivered notices — each the target, who changed it
   (a tab or a workspace by number, an evaluation, `disk`) and when, the base Claude read it at and
   the new one, the new source when it is at most 2 000 characters — head the reply to its next call
   naming it, before the call's own result. C.4's `changesElsewhere` becomes these notices. A notice
   is *delivered* when a reply carrying it was sent and not cancelled, within the size Claude Code
   passes inline (a reply that would exceed its 50 000 characters, saved to a file the model may not
   read, delivers none, and the next reply repeats them). Nothing else delivers: neither a watch
   task's result (item 5), which may reach the model after Claude's next step, nor the hook's note
   (item 7).
2. **The notice gate.** Before a workspace's call that changes code or runs code — `save_method`,
   `remove_method`, `remove_protocol`, `define_class`, `remove_class`, `define_package`,
   `remove_package`, `adopt_changes`, `evaluate`, `run_tests` — the endpoint settles the notifier
   (`flush`, as replies settle today) and refuses the call before effect with
   `dependenciesChanged`, the notices in it, while any is undelivered; Claude reads them and calls
   again. An evaluation and a test run are held too, because they install methods (a fixture's
   `addSelector:withMethod:`, an evaluation's own compile): without the gate, the user saves
   `Shape >> area` and Claude's evaluation recompiles it before any notice. The cost is one round
   trip per batch of pending notices, never one per call: once delivered they hold nothing back.
3. **The base on every write** (E.2 extended): `method_source` and `describe_class` answer `base`,
   an opaque token of the epoch and the hash; `save_method`, `remove_method`, `remove_protocol` (a
   base per method), `define_class` of an existing class and each method in its `methods`,
   `remove_class`, `define_package` of an existing package and `remove_package` carry it — "absent"
   for a new target —, and `workspace` is required on every tool of item 2: arguments made required,
   toolset 2 (E.10). A write whose target changed since its base is refused `stale`. A removed class
   of which the image still holds a version is no new target: `define_class` on "absent" is refused,
   and the text says that the class was removed and names the reader of its base.
4. **A workspace knows its Claude Code session.** The workflow skill's text substitutes
   `${CLAUDE_SESSION_ID}`, and the skill has Claude pass it to `open_workspace` as `client`, so that
   a workspace is tied to the session that opened it and the hook of item 7 reports a session's own
   workspaces.
5. **A watch task** (push, question K1): `watch_changes { workspace }`, for a client whose request
   carries the tasks extension, is answered as a task (`pollIntervalMs` 2 000) that completes with
   the workspace's notices once there are any, or empty after ten minutes; the skill opens one per
   workspace and opens it again after each result. A workspace holds one; it is no call in flight
   for J.5's quiet points; it ends with the workspace. Without the extension the tool answers at
   once with what is pending. Its result tells Claude sooner but delivers nothing: the notices stay
   undelivered until a reply heads them, so the gate holds Claude's next write either way. It is
   opt-in — a `userConfig` option of the plugin, `watch`, off by default, passed to `manytalk mcp`
   and named in `image_info` —, because Claude Code's settings that make Claude wait for its calls
   (`CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS` at `0`, `CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND` at `1`)
   would turn a watch task into a call the session waits on, up to its ten minutes; the guide says
   not to switch it on with them. A result that wakes an idle Claude carries no request of the
   user's: the skill has Claude report the change and ask the user what to do, never act on it
   unasked.
6. **The approval** (question K4). A write that would replace a version another writer made — the
   target's latest change not this workspace's, whatever base the write names, a merge included —
   asks the user, not the model: the image answers with an `elicitation/create` in form mode — the
   target, who changed it and when, the two versions' difference cut to 40 lines (sources, no
   credential, as form mode allows), one choice, `replace` or `keep` — as an `InputRequiredResult`
   of the call. No write is answered as a task, so that Claude never goes on working before a write
   has settled; the approval therefore rests on the plain call's multi round-trip path, which the
   specification gives every `tools/call` but Claude Code documents only inside a task's
   `input_required` status: WS-MV3's session confirms it. Should it not show the dialog, the
   fallback is to answer such a write as a task whose status is `input_required` (the documented
   path), and while it waits the workspace's other calls of item 2 are refused `awaitingApproval`,
   so that Claude cannot build on a write that has not settled. The answer is read from the retried
   request's `inputResponses` and `requestState` alone, never from tool arguments, and the
   `requestState` carries an HMAC under a key of 16 bytes of operating-system entropy made at the
   endpoint's start, the tool, a digest of its arguments, the workspace, the other change's `seq`,
   the target's state and an expiry of ten minutes, consumed once (the multi round-trip page's
   rules). `replace`, with the target still as the user saw it, applies the write, journaled with
   both states (J.3); `keep`, `decline` or `cancel` change nothing, and the tool answers `declined`
   with the other version. Since the rule asks whenever the other writer's version would be
   replaced, reading again and saving again asks again: no memory of declines is needed, and no base
   passes round the user. A client that cannot show the dialog (Claude Code with `-p`, which
   declares elicitation all the same) never answers it, and nothing is written; the skill then has
   Claude tell the user. Once Claude's version stands, its next write to the target asks nothing.
7. **Between turns**: the plugin's `UserPromptSubmit` hook, of type `mcp_tool`, calls a new tool,
   `notices`, with Claude Code's `${session_id}` as its `client`, and its answer becomes
   `additionalContext`: counts and the workspaces' numbers alone, no free text ("2 changes by other
   writers to code that workspace 3 depends on; call a manytalk tool naming it"), since a hook's
   context reaches Claude as a system reminder. It stays within J.5's 5 seconds and says nothing
   when nothing changed; J.5's rule that a hook adds no context is amended for it alone.
8. **The skills** (WS-CC1): the workspace on every call; `watch` what was taken into account outside
   the tools and `unwatch` what no longer matters; keep a watch task open where `image_info` says
   the watch is on; on a watch task's result that wakes it, report the change and ask the user,
   never act on it unasked; on notices, read again before building on what changed; on
   `dependenciesChanged`, `stale` or `declined`, read, merge and tell the user.

*Amended 2026-11-24 19:10 by slice WS-MV3b: approval in the browser page* (the administrator's
decision D142; the design in WS-MV3b's notes below). Item 6's dialog can be answered by Claude
Code's `Elicitation` and `ElicitationResult` hooks and the Agent SDK's `onElicitation` callback, so
that the image cannot tell their answer from the person's (WS-MV3's review, M3). The approval can
therefore also be given in the browser page on the same image — `serve --mcp`, or `manytalk mcp`
with `--web-port` —, which no hook answers and whose token the user's own deny rules must keep
from the model (the plugin has none; WS-MV3b's review, m4: without them a model with a shell reads
the token file and answers as a tab):

- every approval the endpoint asks is listed in every tab, under **Approvals** — a banner over the
  tools while one waits —, with the dialog's text and difference, who asks and how long it stays
  answerable, and **Replace** and **Keep** (**Accept the files** and **Keep** for `checkpoint`'s
  accept); the approval's number is a name, never its `requestState`;
- the page's answer goes from the tab's session to the listener, which takes it only from a live
  tab presenting its session id, and from there to the endpoint, which settles it by the one path,
  `settle:decision:answer:for:`: a held call — the legacy era's, an approval task — is applied or
  declined at once; under 2026-07-28, where no call is held while the user answers, the decision is
  kept in the approval for the retry;
- the retry finds it by its `requestState` (Claude Code's dialog answered meanwhile: the first
  answer decides), and the model's own repeated call, with the same tool, arguments and workspace,
  by matching the approval — so that a client that shows no dialog (`-p`, or one that declares no
  elicitation) is answered `approvalPending` while a page serves, where it was refused
  `approvalUnavailable`;
- an approval expires as before, ten minutes after it was asked, and goes from the page then, when
  a retry consumed it, when the dialog's answer declined it, at its workspace's close and at the
  endpoint's stop; a call after it asks again;
- `--approve-in browser` (both commands; `any`, the default, takes either answer) makes the page's
  answer the only yes: the dialog then offers `continue` and `keep`, its `keep` writes nothing, and
  its `continue` holds the retry up to a minute for the page's answer — a hook that answers the
  dialog can decline, never approve.

The elicitation dialog stays. No tool takes a decision, and the page's answer needs its token —
the user's settings keep it from the model, the plugin cannot — and a live tab's session id, which
an evaluation's own process does not reach; since WS-MV3b's review no evaluation reaches the web
server's sockets either (the host binds each handle to its holder).

*Amended 2026-11-24 by the administrator's decision D143: what K guards against.* The notices, the
gate and the approvals protect the user against the model acting on stale knowledge or overwriting
the user's work by mistake. They are not a sandbox against a model that sets out to circumvent
them: `evaluate` runs any code in the image whose code enforces them (WS-MV3b's second review: a
subclass's method ran in a tab's process and answered the approvals; a replaced method of the
endpoint skipped the question), and the limit there is Claude Code's own permissions and the
user's settings. D142's page adds an answer no Claude Code hook can give; it adds no guarantee
against an evaluation that subverts the image. The image's own code — what the build loaded and
nobody changed since, every package of the build that is not the application's — counts as
another writer's (the writer `image`): item 6 asks before the tools replace it, and an evaluation
is refused it (WS-MV3b's notes, D143). Since slice WS-MV6 the privileged processes take plain data
alone at their boundaries — the services a program can reach their protocol alone, every request's
arguments told by class, what crosses back into the endpoint, a tab and the Transcript a String —,
an evaluation claims no image code by a record or by naming the application's packages, and an
actor it starts any way carries its writer; what stays is a message of a service's own protocol
sent past its class side, which names whatever its sender writes into it (WS-MV6's notes).

*Amended 2026-11-25 by the administrator's decisions D144 and D145: the writer, and a grant for one
session* (slice WS-MV7; its notes below). Item 6's "another writer" is no longer another workspace:
**the writer of an MCP change is the Claude Code session that made it** — item 4's `client`,
`${CLAUDE_SESSION_ID}` —, so that every workspace of one session, and the same session after `claude
--resume` or a restart of the image or its supervised child, overwrites its own code without the
dialog; the change journal's lines name the session (`client`, J.3), and the record of latest
writers restored at a start (WS-MV3's m5) names it too, a crash's continued session keeping the
session before's writers under its own. A workspace without a `client` — a UUID, bound over stdio to
the session the plugin's prompt hook names (the review's m3) — is a writer of its own, as before;
every tab of the browser page is one writer, the browser, by the same principle. The notices (item
1) and the base (item 3) stay per workspace; another session, the browser, `disk` and D143's `image`
stay other writers. Item 6's dialog gains a third choice for a workspace a session opened,
**replace, and don't ask again for this session** (D145): a grant to that session to replace other
writers' versions without asking while it has a workspace open in this image, given in the dialog or
the page (the page alone under `--approve-in browser`) by the one answer path, listed and revocable
in the page's Approvals view, never covering the image's own code, never opening the gate (item 2),
never kept across a restart.

*Amended 2026-11-25 by the administrator's decision D146: one writer name for all of one's Claude
Code sessions* (slice WS-MV8; its notes below). The option D144 left open is built: the plugin's
`userConfig` option `writer`, `ClaudeMCP` by default, passed as `manytalk mcp --writer
${user_config.writer}` (`serve --mcp` takes the same flag), names **one writer for every Claude Code
session the entry serves** — `Claude Code <name>`: every workspace a session opens with its `client`
is that writer in the endpoint's record, the notifier's and the change journal's lines (`client`,
the name), so that a later session replaces an earlier one's code without item 6's dialog, the
restore after a restart keeps the name a change was made under, and D145's grant is the name's
(**replace, and don't ask again for Claude Code ClaudeMCP**), ending with the name's last open
workspace. The integrator's reading, for the administrator to confirm or change: the word
`session` (or an empty value) keeps D144's writer per session — the option's text says to type the
word, since Claude Code may resolve a cleared option to its default (WS-MV8's review, m1) —, and
**two sessions working at once under one name are one writer**, replacing each other's code unasked,
while the notices (item 1), the gate (item 2) and the base
(item 3) stay the workspace's, so that each still hears of the other's changes. The workspace keeps
its session for item 7's hook and the stdio binding; a workspace without a `client` stays a writer
of its own.

*The test: does Claude learn of a change to something it took into account before it acts on it?*

- **Before its next call that changes or runs code: yes**, for every change made before that call
  reached the image, since every code change announces itself (K.2) and the gate holds the call
  until the notices are delivered; the base and the approval guard the target against a change that
  comes while the call runs, and a change to another registered item during the call comes in its
  reply.
- **Before its next tool call of any kind: no — with its reply**, or sooner by the watch task where
  Claude Code serves tasks. For a read that is in time: Claude reads the notices before the result.
- **The gap.** (i) Between a change and Claude's next call naming the workspace, Claude may act
  outside the image — run a shell, edit a file, answer the user — on what it read before. The watch
  task narrows this to the poll interval and to when Claude Code hands a result over mid-turn,
  which is unconfirmed; without it, nothing reaches Claude there. (ii) A turn that ends without
  another call learns through the watch task (an idle Claude starts on it) or, without one, at the
  next prompt through the hook, in Claude Code with hooks on. (iii) A call that names no workspace
  registers and learns nothing: required on the calls of item 2, the skill's rule for reads.
  (iv) A subagent's calls get no task (main conversation alone): pull and the gate only.

**K.5 The alternative the administrator named: a read-only lock while a session is active.**

- *What.* While a `--project` MCP session works on the image — from its first `open_workspace` to
  the close of its last workspace, C.4's idle close included —, the browser's tabs view and
  evaluate but do not edit: every code-changing operation of a tab is refused before effect with
  `readOnly`, and the page disables Save, Remove and New with a banner that names the workspace.
- *Taking over.* **Take over editing** in any tab gives the floor to the browser: the workspaces'
  code-changing calls are then refused `readOnly` ("the user took over editing at 10:42"), the
  refusal being Claude's notice; **Give back to Claude** returns it, and the last workspace's close
  returns it to the browser for good. One holder at a time, shown in every tab and in `image_info`.
- *What it buys.* No concurrent edits between the browser and Claude: no conflict, no notices of the
  user's edits, on every client, with no push and no gap for the browser's edits.
- *What it costs.* The user cannot contribute while Claude works — the administrator's basic idea
  gives way to taking turns; each contribution is a handover both ways; a forgotten workspace keeps
  the browser read-only until its idle close or a click. It does not cover what tabs' evaluations
  install (still allowed and announced), hand edits on disk, or other processes (K.7). Small to
  build: one flag the image's code path consults, a banner, two buttons, a tag.
- *As a mode* (question K1 (d)): the registry always on, the read-only lock a choice the user makes
  per image — **Claude edits alone** —, for a task the user wants to watch rather than join.

**K.6 The journal and recovery in the main case.** One image keeps WS-RJ1's one journal (J.3), whose
lines carry the session's id and their writer — a workspace, a browser session, an evaluation — as
built on its branch; a deliberate replacement records both states. A recovery or rewind (J.4, J.7)
that would set a tab's change aside asks the user as K.4 item 6 does. J.7's check refuses every
code-changing call while the sources root differs from the last snapshot (`refusesForFiles:` on
WS-RJ1's branch, each file already attributed); it should refuse only a call whose target differs,
so that a hand edit of another file does not stop Claude — a small change for WS-RJ1 itself.

**K.7 The secondary case: two processes on one project.** *(Built by slice WS-MV5 under K6 (b): see
its notes.)* Two images writing one sources root lose
each other's work: the `SourcesWriter` reads a file, replaces one chunk and renames the whole file
over it, `syncClass:` renders every chunk from its image, and `stale` compares one image's epochs.
C.3's lock prevents it by refusing the second start. Two ways (question K6):

- (b) **One writes, the other reads** (recommended). C.3's operating-system lock marks the writing
  process — taken under every `--project`, a browser-only `serve --project` included, which
  re-instates for it the lock WS-K38 built and D139 withdrew, now as a marker that refuses no start.
  A second `manytalk mcp --project` or `serve --project` starts read-only: it browses, evaluates and
  tests, and its code-changing tools and tabs refuse `readOnly`, naming the writing process —
  "attach to its server" only when that process serves HTTP; a stdio `manytalk mcp` offers nothing
  to attach to, so the reply says to work in that session or stop it. When the writer ends, the
  read-only process may take writing over, after taking in what the writer wrote through K.8's
  approval (or restarting from the files); it keeps no journal while read-only and opens the
  project's journal as WS-RJ1's start does when it takes over. About M. *Built by slice WS-MV10
  (its notes):* the end noticed by the process that holds the floor trying the lock every two
  seconds, K.8's period — the supervisor's parent's loop, a browser-only server's serving loop
  —; the take-over all or nothing, the lock first, then `mcp.writer`, the leftovers, the journal
  and only then the floor, the image's tools refusing `readOnly` until its endpoint started the
  journal; the writer's files offered, never overwritten: they stay `diverged`, refused by the
  compare, and the notice names `adopt_changes` and the restart from the files; a journal the
  writer left without its `stop` is set aside as the previous session, recovered neither under the
  running image nor by a later start, what the writer installed by evaluation lost with it (the
  notes' departure 2, as corrected after the review).
- (a) **Both write.** Each write compares every file it changes with what its image last read or
  wrote there (a hash) and, where the file changed, the change's own targets chunk by chunk with the
  image's state before the change — equal, it replaces those chunks and keeps the other writer's;
  different, it refuses with `conflict` —, after a pre-check before the image applies the change.
  The base of a merged file is kept per chunk, so that a later `syncClass:` keeps the other writer's
  chunks rather than rewriting them; one change's compares and renames are serialised for
  milliseconds by a mutex per sources root (std's `File::lock` on a file under `~/.manytalk/locks/`,
  which excludes processes of one machine, not a second machine on a network share); each process
  keeps a journal of its own (`build/journal/<session>/`, the store shared, liveness by an OS lock
  held on a sidecar file, since Windows' mandatory lock would hide the journal, WS-K35's case).
  About L.

In both, every write compares the file with its base before replacing it, so that a hand edit or a
checkout is refused rather than overwritten; K.8 notices files changed under the image; and a start
loads the image it built, not the path `<dir>/build/<name>.mtimage`, which another start — or
`manytalk test --project`, today already — may have replaced since. The leftover temporaries stay
safe (each name carries its writer's pid; only a gone writer's is removed), and the token files are
a process's and a port's (D.3, WS-MC3's m2), as today.

**K.8 Files changed under a running image** (question K7). *(Built by slice WS-MV5: see its notes;
slice WS-MC5 made the sources writer's cut read a comment on a definition line as mt_syntax's
reader does, and guards every write by reading the new text back: its notes.)* F.4 says the image
does not see them, and
question 7 of D119 decided "not now" for a tool that takes edited files in; this reverses both, and
J6's option (b) (D122). By polling: before every MCP call (J.7's comparison per file) and every 2
seconds while a tab is connected — std alone; a file watcher (FSEvents, inotify,
`ReadDirectoryChangesW`) would be three new foreign functions for ADR-007's list, or a dependency. A
file whose chunks differ from the image — a hand edit, a checkout, Claude Code's own `Edit` of a
Tonel file, under K.7 (a) the other process — is a change of origin `disk`: it notifies the
registrations of the targets that differ, the views show it, and `image_info` lists it as
`diverged`; a write of such a target is refused until it is resolved. `adopt_changes` (by paths or
targets; **Load from disk…** in the browser) takes the differences in through PackageManager
under the session's rules (B.5's refusals), after the user's approval through elicitation when
Claude asks for it; a target that changed in both is chosen one by one. A difference that is an
earlier unit's snapshot keeps J.7's `rewind_image`. *The stamps, as built by WS-MV5, WS-MC4 and
WS-W2:* the poll and J.7's comparison read a file only when its stamp — size and time, and on
POSIX its inode and change time — differs from its base's, or when the base's stamp was read
within two seconds of the file's last write (git's "racily clean" rule, measured against the
base's own read), since a same-size write within one tick of Windows' file clock shares a stamp.

**K.9 The slices, the order and the machines.**

| Slice | What | Size | After | Machines |
|---|---|---|---|---|
| WS-MV1 | The stream in the image (K.3): the notifier's `seq`, origins and packages, the ring, `changes.subscribe`, the counting gaps, the code-modification primitives announcing — outside the build's load step (B.7), which installs the application's methods by the primitive before anything subscribes — and the unannounced epoch as a gap, which changes WS-RJ1's seam (J.9: such a change, today found by the epoch's advances alone, becomes an announced `#installed` entry, the epoch comparison kept as the backstop); and, unless question K1 chooses (c), the registry (K.2): `CodeAspect`, `addDependent:`, `update:with:from:`, the matching, the bounds; corpus tests under both executors | M | question K1 | Release machine |
| WS-MV2 | The browser (K.3): views that register, the resync, the compare view and the retired second save, the New panes' "absent" base and the protocol field as unsaved text, origins named, **Changes**, **Follow**, the marks, the `activity` events; `docs/use/web-tools.md`; the browser check's `--edit` leg with a conflict and a gap | M to L | WS-MV1 | Release machine |
| WS-MV3 | Claude Code (K.4): the registrations, `watch`, `unwatch`, the notices and their delivery, the gate over code-changing and code-running calls, `base` and `workspace` required (toolset 2), `client` from `${CLAUDE_SESSION_ID}`, the watch task and the tasks extension's `tasks/get` and `tasks/cancel`, the elicitation in a task and on a plain call, `notices` and the hook, the skills' rules (with WS-CC1, or after it); the opt-in `watch` option; the administrator's Claude Code session confirms `input_required` on a plain call — the approval rests on it, else the task fallback with `awaitingApproval` —, when a task's result reaches the model mid-turn and `${session_id}` in a hook's input | L | WS-MV1 | Release machine; the administrator's Claude Code for one session |
| WS-MV4 | The read-only lock (K.5), if question K1 takes it | S to M | WS-MV2, WS-MV3 | Release machine |
| WS-MV5 | Two processes and files on disk (K.7, K.8): the base and the compare before every write, the poll feeding the registry, `adopt_changes` and **Load from disk…**; under K6 (b) the lock as a marker under every `--project` and the read-only second process, under (a) the chunk merge, the mutex and a journal per session | M under (b), L under (a) | WS-MV3; WS-RJ1 | Release machine |
| WS-MV6 | The audit of WS-MV3b's second review (D143): plain data, told by `SystemChange class >> classOf:`, at the boundaries of the privileged processes — the notifier's other requests, results and failures printed over MCP, a tab's own process, the Transcript, the listener and its board, the sources writer, the journal's recorder, `PackageManager apply:` of a program's change object, the endpoint's workspaces —, and an actor spawned through `privateSpawn:spec:` with no writer; hardened as far as the readings show is worth it. Built 2026-11-25 (its notes): every group closed but a service's own protocol sent past its class side with another writer's words | S to M | WS-MV3b | Release machine |
| WS-RJ1 | grows by J.7's refusal per target (K.6), and its seam takes the primitives' announced installs from WS-MV1 (J.9) | — | — | Release machine |
| WS-MC4 | About half an hour more: two `manytalk mcp` on one project, the lock under `LockFileEx`, the poll's times on NTFS, Claude Code's elicitation dialog on Windows | — | — | The administrator's Windows machine, told a day ahead |

About L to XL in all, by questions K1 and K6. The lock stays as it is until WS-MV5 has merged
(D139). Streams: the corpus and the page are stream E's; the host's side (the compare, the poll's
primitive, the lock's new use) is `crates/manytalk`'s with stream E. The slices amend ADR-021 C.7
(the registry, the stream's numbers and origins, the primitives announcing) and D.6 (the compare
before a write), ADR-008 (`changes.subscribe`, the read-only floor), A.4 (elicitation and the tasks
extension taken), `corpus/Web-Server/PRIMITIVES.md`, `docs/use/web-tools.md`, `docs/use/cli.md`,
`SECURITY.md` and the guide (G).

**K.10 Questions for the administrator.** *Decided 2026-11-24 (D140): every question as
recommended — K1 (b), K2 (a), K3 (a), K4 (a), K5 (a), K6 (b), K7 (a), K8 yes; WS-MV4 is not built.*

K1. **Claude Code and the browser on one image** (K.2 to K.5): (a) the dependency registry, its
notices pulled in replies with the gate; (b) (a), and pushed as well by a watch task where Claude
Code serves MCP tasks; (c) the read-only lock alone; (d) (b) with the read-only lock as a mode the
user chooses per image (**Claude edits alone**). *Recommended: (b)*. The administrator's condition
— "If this is not possible via MCP" — is met: MCP delivers the registry. The guarantee is pull, for
every client: the notices head the replies, and the gate holds any call that changes or runs code
until they are delivered. Push is an extra: the tasks extension, a public beta in Claude Code's
interactive sessions (v2.1.304 or later, the main conversation alone), opt-in, which tells Claude
sooner and wakes an idle Claude — which then reports the change and asks the user, never acting on
it unasked. The gap left is Claude's action outside the image before its next call, narrowed by the
task. (d) adds a watch-only mode for S to M; (c) gives up contributing; (a) is (b) without the
extra.

K2. **What holds Claude back** (K.4): (a) the gate over every call that changes or runs code —
evaluations and test runs included —, until the pending notices are delivered; (b) the gate over
code-changing calls alone; (c) notices alone, no gate. *Recommended: (a)*: an evaluation or a test
run installs methods as well as a save does; the cost is one round trip per batch of pending
notices, not per call; (b) lets an evaluation recompile what the user just saved; (c) lets Claude
write over an edit it has not been told of.

K3. **What registers** (K.2): (a) reads implicitly, with `watch` and `unwatch` for the rest, bounded
(2 000 a workspace, coarsened); (b) `watch` alone; (c) reads alone. *Recommended: (a)*: reads are
most of what Claude takes into account and cost it nothing to register; (b) rests on the model's
diligence; (c) misses what Claude saw in an evaluation's or a test's output.

K4. **The user's approval** (K.4 item 6): (a) MCP elicitation from the image whenever a write would
replace another writer's version, merges included — the answer reaching the image, never the model,
single-use and bound to the target as the user saw it —, on the plain call, since no write is
answered as a task; that path is the specification's but documented by Claude Code only within
tasks, so WS-MV3's session confirms it, the fallback a write answered as a task that waits in
`input_required` while the workspace's other writes are refused; nothing written where no dialog can
be shown; (b) the plugin's `PreToolUse` hook answering `ask`; (c) the skill alone. *Recommended:
(a)*: it takes elicitation, which A.4 set aside, so that the image enforces the approval for every
client that can ask; (b) proves nothing to the image and lets the write through with hooks off; (c)
rests on the model.

K5. **The classic protocol** (K.2): (a) `CodeAspect` with `addDependent:` and `removeDependent:`,
dependents receiving `update:with:from:` (the aspect's kind, the change, the aspect), `subscribe:`
kept as a dependent of every aspect; (b) the service's names alone; (c) `Object >> addDependent:`
over a table of dependents. *Recommended: (a)*: the standard form where it fits ManyTalk; (c) is
mutable global state (ADR-014) holding views across domains.

K6. **Two processes on one project** (K.7): (a) both write, under the compare, the chunk merge, the
mutex and a journal each; (b) one writes and a second process serves read-only — C.3's lock taken
under every `--project`, a browser-only `serve --project` included, which re-instates the lock D139
withdrew as a marker that refuses no start. *Recommended: (b)*: the main case is one image, which
(b) keeps whole, at M rather than L, with RJ1's journal as built; (a) is the answer should two
Claude Code sessions need to write one project at once, each in its own image.

K7. **Files changed under a running image** (K.8): (a) noticed by polling, notifying the registry,
taken in by `adopt_changes` on approval — reversing D119's question 7 ("not now") and J6's (b); (b)
a file watcher (new foreign functions or a dependency); (c) not noticed, F.4 as today.
*Recommended: (a)*: std alone; (b) only should the poll's cost show on a large sources root; (c)
leaves Claude's dependencies blind to hand edits and checkouts.

K8. **The slices** (K.9): WS-MV1 to WS-MV5, WS-MV1 once K1 is decided, WS-RJ1 taking J.7's refusal
per target, toolset 2, the lock changed last, WS-MC4 half an hour longer. *Recommended: yes.*

**K.11 What this section does not settle.**

- *Claude Code beyond its documents*, read in WS-MV3's session with the administrator's Claude Code:
  whether an `InputRequiredResult` on a plain `tools/call` shows the dialog (documented for tasks
  alone); when a task's result reaches the model while Claude is mid-turn; whether `${session_id}`
  is substituted into an `mcp_tool` hook's input and `${CLAUDE_SESSION_ID}` into the skill as the
  documents say; how Claude Code treats a task that stays `working` for hours.
- *The registry's cost* — memory per registration, the matching per change, the senders' lists —
  and the poll's on a large sources root: read in WS-MV1 and WS-MV5.
- *No automatic merge* of two versions of one method: the compare view and the agent merge.
- *An application's own views*: a `Model` for applications is not this section's.

**K.12 Sources of this section** (read on 2026-11-24).

The Model Context Protocol:

- resources, revision 2026-07-28:
  <https://modelcontextprotocol.io/specification/2026-07-28/server/resources>
- subscriptions:
  <https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/subscriptions>
- multi round-trip requests:
  <https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/mrtr>
- elicitation:
  <https://modelcontextprotocol.io/specification/2026-07-28/client/elicitation>
- the key changes of 2026-07-28:
  <https://modelcontextprotocol.io/specification/2026-07-28/changelog>
- resources, revision 2025-11-25:
  <https://modelcontextprotocol.io/specification/2025-11-25/server/resources>

Claude Code:

- MCP (list changes, MCP tasks, elicitation, resources, channels, the runtimes):
  <https://code.claude.com/docs/en/mcp>
- hooks (`PreToolUse`'s decisions, `additionalContext`, `mcp_tool`, `asyncRewake`, `FileChanged`,
  `Elicitation`): <https://code.claude.com/docs/en/hooks>
- plugin components (monitors, hooks in plugins):
  <https://code.claude.com/docs/en/plugins/components>
- the tools reference (the Edit tool on a changed file, the Monitor tool):
  <https://code.claude.com/docs/en/tools-reference>
- how Claude Code works (the note of a file changed on disk, the permission modes):
  <https://code.claude.com/docs/en/how-claude-code-works>
- skills (`${CLAUDE_SESSION_ID}` in a skill's text): <https://code.claude.com/docs/en/skills>
- channels: <https://code.claude.com/docs/en/channels-reference>

## Consequences

- An application developer gets Claude Code in a live image of the application: browse, evaluate,
  inspect, change with every change written to the application's files, test live and from the
  files, read the diagnostics — the web tools' operations, one implementation, for the browser and
  the agent alike.
- Applications get a place of their own: a project, its sources root, an image built from the
  kernel's root and its own; the kernel is a dependency, never written under a project.
- New surface: the `mcp` command, `serve --mcp` and `/mcp`, with a token of its own and `Host` and
  `Origin` checks that harden the page and `/ws` as well. The write grant stays one directory.
- No dependency is added (ADR-007): JSON-RPC in the corpus over `Json`, the host moving lines. No
  change to the image format, the bytecode or the runtime layout.
- Costs: the endpoint follows MCP's revisions (two eras now, a twelve-month deprecation window by
  MCP's policy); the skills are kept true by a rule and a check; the evals cost model calls.
- Under `serve --mcp` the browser and the agents share an image: several agents work side by side,
  each in its workspaces; the developer sees their workspaces among the processes and their changes
  in the browser, and can cancel their evaluations.

## Amendments to earlier records (applied by the slices named)

- **ADR-008** (WS-MC1a, WS-MC3): the `/mcp` route; the workspaces as durable sessions with the role
  `mcp`; the MCP token of its own, presented as `Authorization: Bearer` on `/mcp` alone, with
  `--mcp-token-file`, and the page's `--token-file`; `Host` checked on every request and `Origin` on
  `/mcp` and `/ws`; the read-only profile.
- **ADR-009** (WS-AP1): the build reads several roots, ordered together by requirements, and writes
  its image atomically; a load step after phase 2 runs the application's class-side initialisation
  unprivileged (B.7, question 5).
- **ADR-021** D.6 and D.8 (WS-AP1): under a project the grant is the application's sources root,
  the writer confined to the application's packages, B.5's refusals; G.1 (WS-CC1): the archive
  carries `claude-code/`.
- **ADR-007** (WS-MC1a): a note that the endpoint adds no dependency; (WS-K38) a note that D127's
  `signal` takes a third signal, `SIGHUP` (D139), with no foreign function added.
- **ADR-008** (WS-RJ1): what a rewind's restart in place does to the listener and the tokens under
  `manytalk mcp --web-port`; **ADR-021** C.1 and D.6 (WS-RJ1): the manager's journal turn with its
  writer and a replay's expectation, the writer's snapshot and the host's restoration.
- **ADR-021** C.7 and D.6, **ADR-008** (section K, decided by D140; WS-MV1 to WS-MV5): the dependency
  registry, the change stream's numbers, origins and gaps, the code-modification primitives
  announcing, the page's `changes.subscribe` and the read-only floor, and the compare before a write
  (K.2, K.3, K.5, K.7).
- `docs/use/cli.md`, `docs/use/web-tools.md`, `SECURITY.md`, `docs/maintain/development.md`, the glossary, the
  README, `getting-started.md` and the CHANGELOG with each slice (G).

## Questions for the administrator (item 10; decided on 2026-11-19 by D119)

The administrator, 2026-11-19 15:38: "As recommended, except: 9: a separate token for /mcp. 10:
several workspaces by handle." The record follows the decisions — D.3 and D.5 for question 9, C.4
and E for question 10 —, and the options stay as they were put.

1. **The transports** (C.1): both, over one handler in the image, stdio first, HTTP second.
   *Recommended: yes.* stdio alone leaves out sharing an image with the browser; HTTP alone needs a
   server started by hand and a token delivered for every session.
   *Decided 2026-11-19 by D119*: as recommended.
2. **Both eras of MCP** (C.2): the modern revision 2026-07-28 and, through `initialize`, the legacy
   2025-11-25 and 2025-06-18, with a legacy session id over HTTP. *Recommended: yes*, the legacy
   half dropped once Claude Code's v1 runtime and the other clients in use no longer need it.
   Otherwise the modern alone, which shuts out every client on the v1 runtime.
   *Decided 2026-11-19 by D119*: as recommended.
3. **Application projects** (B.2 to B.5): `project.st` with a sources root, `build` over several
   roots, the application's package set, and write-back confined to it. *Recommended: yes.*
   Otherwise (a) a manifest listing the application's packages by name, which says what the
   directory already says; or (b) the kernel's corpus copied beside the application's packages,
   which makes every application a fork of the kernel.
   *Decided 2026-11-19 by D119*: as recommended.
4. **Overrides of kernel methods** (B.5). Under a project, saving or removing an existing kernel
   method and removing a kernel class's protocol are refused before effect; new extension methods
   stay allowed. *Recommended: refuse overrides until parcels give them a home.* An override changes
   the kernel for every process of the image — the browser's, the listener's, the kernel's own tests
   —; two files would define one method, which the build refuses today; and `verify` would no longer
   prove that the image's kernel is the release's. *Otherwise allow them with a marker*: an override
   filed under a category of its own (`*Shapes-override`) or marked by a pragma, the build letting
   an application root's method replace the kernel's and recording it, `image_info` and `verify`
   naming every override. Classic Smalltalk patches its base this way, and some applications need it
   — a kernel class's `printOn:`, a fix awaiting a release —, but each override is a fork of the
   kernel that the next release may silently break.
   *Decided 2026-11-19 by D119*: as recommended, overrides refused.
5. **The application's class-side initialisation** (B.7): (a) after the boot, unprivileged, in a
   load step of `build --project`; (b) in the privileged boot, with ADR-009 Decision 1 amended; or
   (c) an explicit entry point named in `project.st`. *Recommended: (a)*: one rule for classes built
   from files and classes defined in the image, and no privilege for application code.
   *Decided 2026-11-19 by D119*: as recommended, (a).
6. **Changes made by evaluation** (F.3): (a) the writer follows `SystemChangeNotifier` for the
   application's packages and writes them too; (b) **report them**: the session records every change
   the notifier announces in an application package that did not come through the writer, lists them
   in `image_info` and in the next reply's warnings, and a save through the tools writes one
   deliberately; or (c) leave them the image's alone, as the browser's workspace does today.
   *Recommended: (b).* (a) would also write what tests install — a test's fixture compiles methods
   with `addSelector:withMethod:` into the classes it changes, and `run_tests` would put them on
   disk —; (c) leaves an agent's unwritten change to be found by `manytalk test --project` alone.
   *Decided 2026-11-19 by D119*: as recommended, (b).
7. **Files edited on disk** (F.4): a later tool, `load_sources`, that reads changed files of the
   application into the running image through `PackageManager`. *Recommended: not now*:
   **Reconnect** gives a fresh image from the files; decided after the first applications.
   *Decided 2026-11-19 by D119*: as recommended, not now.
8. **The token over HTTP** (D.3): a token file outside every project, read by a `headersHelper`
   (`manytalk mcp header`), the token rotated at every start. *Recommended: yes.* Otherwise a fixed
   token kept in the user's environment and expanded into the configured headers, which outlives
   restarts, so weakens ADR-008's rotation, and whose expansion in Claude Code is unconfirmed; OAuth
   is out of place on a loopback server.
   *Decided 2026-11-19 by D119*: as recommended.
9. **The read-only profile** (D.5), `--mcp-tools read`. *Recommended: yes, with the one token*, as a
   guard against mistakes: a filter on the table, nothing more to deliver. *Otherwise a token of its
   own for `/mcp`*, which never opens the page or `/ws`: the profile then becomes a boundary on HTTP
   for an agent that never sees the page's token, at the cost of a second token to write, deliver
   and rotate, and of the browser and the agent no longer sharing one credential.
   *Decided 2026-11-19 by D119*: the alternative, "a separate token for /mcp" (D.3, D.5).
10. **One MCP session per endpoint** (C.4), shared by the clients of one served image. *Recommended:
    yes*: one agent per image is the case this record serves, and the browser sees one session.
    *Otherwise workspaces by handle*, MCP's own pattern for state across calls: a tool
    `open_workspace` answers a handle, each workspace a durable session with its evaluator, and
    every evaluating or inspecting tool takes the handle. Several agents then evaluate side by side
    in one image, at the cost of an argument on most tools, workspaces an agent forgets until a
    bound drops them, and as many evaluators as agents.
    *Decided 2026-11-19 by D119*: the alternative, "several workspaces by handle" (C.4, E).
11. **The plugin** (H.1 to H.4): `claude-code/` as a marketplace in the repository and the archive,
    the plugin `manytalk` with the server `image`, a project-scope install from a stable path, and
    the six skills. *Recommended: yes.* Otherwise (a) a user-scope install, simpler once but
    starting an image in every Claude Code session on the machine; (b) no plugin: the skills shipped
    as a project template's `.claude/skills/` and the server added with `claude mcp add`, which
    every application copies and no release updates; or (c) the skills in a plugin and the server
    configured by hand, which splits what is versioned together.
    *Decided 2026-11-19 by D119*: as recommended.
12. **The evals** (H.5): the plugin's deterministic check in `check.sh` in every case, and
    `claude plugin eval` (a) as a blocking step of the release gate; (b) **advisory**: run by the
    administrator when a skill changes and before a release, its scores recorded beside the release,
    never failing it; or (c) not at all. *Recommended: (b)*, the threshold and the cost ceiling the
    administrator's. The runs are model calls on the administrator's account, which no agent makes
    (H.5), so under (a) every release would wait on the administrator's run, and three runs a case
    still leave the scores noisy; (c) leaves the skills held by the check alone.
    *Decided 2026-11-19 by D119*: as recommended, (b).
13. **The order and the release** (I): after WS-E10.2, beside stream R's rounds, a minor release of
    its own; the administrator's Claude Code for two sessions (WS-MC1b, WS-MC3) and the
    administrator's Windows machine for about two hours (WS-MC4), told a day ahead. *Recommended:
    yes.*
    *Decided 2026-11-19 by D119*: as recommended.

## What the record does not settle

- *Facts unconfirmed in Claude Code's documents*, each read by the slice named: whether Claude Code
  sends a `progressToken`, and whether progress keeps a call from idling (WS-MC1b, WS-MC3; E.4); how
  the v2 runtime probes a dual-era stdio server (WS-MC1b); whether `${MANYTALK_TOKEN}` expands in
  remote headers (WS-MC3; D.3); whether debug logs record a helper's headers (WS-MC3); which shell
  runs a helper on Windows (WS-MC4); how an `@` mention names a plugin server's resource (WS-CC1;
  E.7: the documents read, the form left to the administrator's session).
- *A durable session without a listener*: whether `ToolSession`'s served mode runs over an in-image
  channel with no listener actor (stdio), or needs a listener-less mode (WS-MC1a).
- *`TestRunner`'s deadline and the hygiene's means*: whether its await can take a deadline, or a
  timer cancels the test's task; which of E.3's steps between tests the image can take today
  (WS-MC2).
- *The workspaces' bound and idle time* (8, an hour; C.4): judgements, revisited after use.
- *A project image's build time* at every start of `manytalk mcp`, for a large application: the
  kernel's is under a second; an application's is to be read.
- *Removing files*: `fileWrite` deletes none, so a removal stays a hand step (F.3).
- *MCP's later features*: the Tasks extension for long runs, `subscriptions/listen` for changes, MCP
  Apps for the browser's views inline; and MCP's next revisions.
- *Several applications in one image, loading without a rebuild, a home for overrides*: parcels
  (M10; B.6).

## Review findings and their resolution (2026-11-19)

An independent review found the record ready for the administrator's questions after fixes: three
majors, eleven minors and three notes. The integrator ruled on them, and this revision answers each:

- **M1, kernel methods**: saving an existing kernel method under any category, an extension category
  included, removing a kernel method and removing a kernel class's protocol are refused before
  effect under a project; new extension methods stay allowed (B.5). Overrides are question 4.
- **M2, the application's class-side initialisation**: the departure from ADR-009 Decision 1, D37
  and ADR-021 C.8 stated, the citation of ADR-009 as support removed, three options in B.7 and
  question 5.
- **M3, tests in a running image**: the application's packages by default, `test.rs`'s hygiene
  between tests and after a cancel, schedule scripts skipped in a served image, and what the run is
  not (E.3).
- **m1**: the limits kept below Claude Code's idle windows, and the plugin's `timeout` (E.4, H.2).
  **m2**: a local marketplace is not pinned by `version`; a stable install path (G, H.1, H.3).
  **m3**: the print string's cut is the MCP layer's (E.6). **m4**: evaluation installs through
  `addSelector:withMethod:`, and question 6 has a third option (F.3). **m5**: the headers checked
  for modern requests, every served revision advertised, `resultType`, `ttlMs` and `cacheScope`, a
  legacy session id scoping cancels (C.2, C.5). **m6**: the project's lock, the atomic image write,
  the clean stop on `SIGINT`, the leftover temporaries (B.3, C.3). **m7**: the token file outside
  every project, the read-only profile without `inspect`, a separate token as question 9's
  alternative (D.3, D.5). **m8**: `class_references` paged, `remove_protocol`, `superclassPackage`,
  the stack's frames, the handles' bound, `epoch` required, the setters left out (E.2). **m9**: the
  eval policy and an advisory option, `allowed-tools` for the invoking turn alone (D.6, H.5,
  question 12). **m10**: re-sized, WS-MC1 split, WS-AP1 after WS-E10.2, the Context updated,
  credentials never an agent's (I, H.5). **m11**: alternatives for questions 9 and 11, question 10's
  alternative restated, the old question 3 split into questions 3 to 5.
- **Notes**: §4.17 to §4.20 cited for what they are (B.6), the plugin's server named
  `plugin:manytalk:image` (E.7, G), the `${MANYTALK_TOKEN}` expansion marked unconfirmed (D.3).
- **Unconfirmed facts**: each marked in the text with the slice that reads it, and listed under
  "What the record does not settle".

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
- hooks (section J): <https://code.claude.com/docs/en/hooks>
- checkpointing (section J): <https://code.claude.com/docs/en/checkpointing>

## Implementation notes of slice WS-AP1 (2026-11-19)

ADR-035 I's first slice: application projects, the ground the MCP slices stand on (B.2 to B.5,
B.7; the administrator's decision D119, questions 3 to 5).

**What was built.**

- **`project.st`** (B.2), read by `mt_syntax::tonel::parse_project` and `read_project` with the
  STON reader of `package.st`: `Project { #name : 'Shapes', #sources : 'src' }`, an optional
  leading comment or `#comment`, unknown keys kept as `package.st`'s are. `#name` is required and
  names the image, so it is refused unless it is letters, digits, `-`, `_` and `.` beginning with a
  letter or a digit; `#sources` defaults to `src` and is refused unless it is a relative path of
  plain components below the project (no `..`, no root, no drive, no backslash). `read_project`
  requires the sources root to be a directory.
- **The build over several roots** (B.3). `mt_syntax::tonel::read_roots` reads every root's
  packages and orders them together by their requirements, the ready package of the earliest root
  first, then by name: with one root this is `read_corpus`'s order exactly, and since no kernel
  package requires an application's, the kernel's packages form a prefix in the order of the
  kernel's own build. A package name two roots define is an error naming both; a method two files
  define is the plan's `already defined in` error, as within one root. `mt_boot::plan_roots` plans
  them as one corpus. `manytalk build <corpus-dir> <root>… -o <image>` takes the roots, the first
  the kernel's and every later one an application's; `--project <dir>` stands for the kernel's
  corpus (`--kernel <dir>`, else the corpus `run` finds) and the project's sources root, the image
  `<dir>/build/<name>.mtimage` unless `-o` names another. `verify`, `run`, `test`, `serve` and
  `lint` take `--project` and `--kernel`; `--kernel` without `--project` is a usage error, and so
  are `--image` and `--sources-dir` beside it.
- **The kernel's build is unchanged.** `build` is `build_application` with no application package:
  the same steps over the same plan (`plan_roots` over one root is `plan_corpus`). Checked: the
  binary of main at `df2b3c02` and this slice's binary build byte-identical kernel images from this
  slice's corpus (SHA-256 `834388b8…c374`, debug builds on the release machine).
- **The atomic write** (B.3), every build's, the kernel's included: `build::write_atomically`
  writes `.<name>.writing-<pid>-<n>` beside the target, flushes it to disk (`sync_all`) and renames
  it over the target, removing it on a failure, so that the old image stays.
- **The corpus hash of a project image** is `BootPlan::corpus_hash` — its one definition, over the
  packages in load order — over both roots, the kernel's packages first. Over the kernel's root
  alone it is the kernel image's hash, so `verify`'s check keeps its meaning for the kernel, and
  `verify --project` (or `verify <corpus-dir> <root> <image>`) proves the kernel's sources and the
  application's: an edit of either, or another release's kernel, is a mismatch. The hash does not
  say which root a package came from; the roots are the command's.
- **The application's package set** (B.4): the package names of the directories under the sources
  root (`mt_syntax::tonel::package_names`), read at every start. `serve --project` grants the
  sources root and hands the names to `WebTools spawnListenerOn:assetsDir:sourcesDir:
  applicationPackages:` as a literal Array of Symbols; the `SourcesWriter` holds them
  (`applicationPackages`, `mayWrite:`). A package defined at run time counts as the application's:
  it is the application's when it is no package the image was built with (`Smalltalk packages`),
  so the set needs no state that changes. *Amended by slice WS-K42 (2026-11-25):* the rules still
  need none, but the names the writer answers — `image_info`'s, `run_tests`' default — now follow
  the tools' definitions and removals (its implementation notes below).
- **The writer's confinement and B.5's refusals.** The `SourcesWriter` writes the files of an
  application package alone: a kernel class's own file is left alone when an application's
  extension of it changes, a kernel package's `package.st` is a warning. `ToolSession` asks the
  writer for the names before every change (one request; a writer that cannot be asked answers
  `#()`, which refuses the kernel's changes) and refuses before effect, as `refused { reason:
  kernel, properties, text }` with the fix in the text: `code.save` of an existing kernel method
  under any category (question 4), and of a method its category files into a kernel package;
  `code.removeMethod` of a kernel method and `code.removeProtocol` of a protocol holding one, before
  any removal; `code.defineClass` into a kernel package, a kernel class's header changed in place,
  a class moved into a kernel package, a new version of a kernel class; `code.removeClass` of a
  kernel class; `code.removePackage` of a kernel package. A method is the kernel's unless its
  category is an extension category of an application package; a new method on a kernel class
  under `*Shapes` is saved and written to `src/Shapes/<Class>.extension.st`. The selector a save
  concerns is read with the in-image `Parser`; a source that does not parse goes on to the
  manager's `compileFailed`.
- **The load step** (B.7 (a), question 5): lowering, boot, load, save
  (`crates/manytalk/src/build.rs`). The application's methods are **not lowered**: the plan lowered
  is the plan without
  them, so the application's classes exist with empty method dictionaries during the boot and no
  extension of the application stands on a kernel class. The boot runs `Smalltalk
  bootstrapExcept:` with the application's class names in the privileged boot process (the doit
  compiled into the pre-boot image and started with `Interpreter::continue_with`):
  `kernelClassesUnder:except:into:` walks the hierarchy as `withAllSubclasses` orders it, comparing
  each class by identity with the application's — found through `Smalltalk at:` — before sending
  it anything, and the boot initialises and seals the classes it found and seals the globals.
  After the drain the load step, from the host and in ordinary processes: assembles every method
  of the application's packages from the plan's compiled method (`assemble_method_into_image`,
  which re-verifies it) and installs it by sending `primAddSelector:withMethod:` in an ordinary
  process (the code-modification primitive without the change record, as the lowering announces
  none); builds each class's `local`, `dynamic` and `once` facilities into region 0 as
  `classDefine` builds a run-time class's (`mt_boot::bind_facilities`, ADR-021 C.8 (a′), reading
  the rules back from the class's generated `initializeDeclaredBindings`); sends each class whose
  class side defines `initialize` that message in an ordinary process of its own, in the packages'
  load order and each package's classes superclass first; drains; and seals the classes' class
  sides from the host (`Interpreter::seal_class_side_by_host`, a new function of `mt-interp`,
  committed on its own: `bindingsSeal` is the boot process's and `classSeal` an unbound class's).
  `build` reports `load: N methods of the application installed, F facilities bound, class-side
  initialize run for I of C classes (…), their class sides sealed`.
- **`run`, `test` and `serve --project`** build the project's image afresh before loading it, the
  build's messages on standard error; **`test --project`** runs the tests of the application's
  packages alone; **`lint --project`** compiles both roots and reports and fixes the application's
  findings alone.
- **The example project** `examples/shapes`: `Shapes` (an abstract value class with two value
  subclasses, a catalog whose class-side `initialize` binds a literal and whose `local Unit := 1`
  is a facility, and `Integer >> isSquare` under `*Shapes`) and `Shapes-Tests` (four tests).
- **Tests.** Rust: `mt-syntax`'s `reads_a_project_file` and
  `several_roots_are_ordered_together_the_first_one_first`; `build`'s
  `the_image_is_written_atomically`; `project`'s and `cli`'s parse tests; `tests/project.rs`, four
  tests over the binary (the example built, verified — and a mismatch after an edit —, tested, run
  and linted; a package and a method two roots define refused, the old image kept; the load step's
  `initialize` unprivileged; the usage rules); `tests/serve.rs`'s
  `a_project_is_served_and_its_write_back_confined_to_the_application` (the browser's operations
  over a real socket). Corpus: four `ToolSessionTest` tests, one per group of refusals and one for
  the confined writer; Web-Tools' 115 tests pass.

**Departures and decisions of the slice, each with its reason.**

1. *The application's methods are installed after the boot, not lowered with the kernel's.* B.7
   moves the application's class-side initialisation out of the boot; with its methods lowered, an
   extension of the application that shadows a selector a kernel class inherits (a new selector of
   that class, which B.5 allows) would run in the privileged boot whenever the kernel's
   initialisation sends that selector there. Installing them afterwards makes "nothing of the
   application's runs in the privileged boot" hold by construction, and an application's methods
   then reach the image as a run-time class's do, through the code-modification primitive. The
   lowering of the kernel is untouched. A finding for the record: B.5 refuses overriding a method a
   kernel class defines but allows one that shadows a selector it inherits, which changes the
   kernel's behaviour for that class as an override would; the slice leaves that rule as written.
2. *The boot never sends a message to an application class.* The kernel's `bootstrap` walks
   `Object allSubclasses`, which sends `subclasses` and `allSubclasses` to every class; an
   application class's class side could answer them. `bootstrapExcept:` stops its walk at an
   application class, found by identity, so the boot's privilege meets no application code even
   before the methods are installed.
3. *The host seals the application's class sides.* No process may seal a bound class but the
   boot's, and asking the boot process to seal them would send them a message; the host applies
   `bindingsSeal`'s effect directly, with no process running.
4. *The facilities are read back from the generated method's source*, as `classUpdate`'s are: an
   application with `local`, `dynamic` or `once` bindings cannot be built with `--no-sources`
   (the load step fails naming the class), and a parenthesised-expression rule is refused as at
   run time — one rule for a built class and one defined in the image.
5. *`removeProtocol`*: refused when the protocol holds a method of the kernel; a protocol of a
   kernel class that holds the application's methods alone (`*Shapes`) is the application's and is
   removed. B.5's "a protocol of a kernel class" is read as a protocol whose removal would remove a
   kernel method, the rule's purpose ("every change that would alter what the kernel's root
   defines").
6. *`run`, `test` and `serve --project` build afresh* at every start rather than reuse an image
   whose hash matches: the image is a build artefact of the sources (D2), a build is about a second
   (B's estimate) — 2.5 s for the example under a debug build —, and the MCP slices build afresh at
   every start too (C.3). *`test --project` runs the application's tests alone*: F.2's "runs every
   test" read as every test of the application; the kernel's 1 600 are the release's, run by
   `manytalk test` on the kernel image.
7. *`build <corpus-dir> <root>…`*: every root after the first is an application's, its classes
   loaded in the load step, so that no form of the command boots application code.
8. *The refusals are the session's, the manager's turn applying the change after them*: a kernel
   method cannot appear between the check and the apply through the tools (none is added under a
   project), so only an evaluation's direct `addSelector:withMethod:` could race one, which F.3's
   reporting (WS-MC1a) is for.

**Findings.**

- An evaluation can still change a kernel method in the image (`Behavior >>
  addSelector:withMethod:`), which no file receives (F.3): the rules bind the tools, the threat
  model is ADR-008's.
- An application package's `#globals` instances are created by the builder as a kernel package's
  are, and only `Processor` and `Transcript` are initialised by the boot: an application that needs
  an initialised global binds it in a class-side `initialize` (`Smalltalk at:put:`).
- The host's `mt_net::sources` rule admits package names of ASCII letters, digits, `-` and `_`, so
  an application package whose name has other characters builds and runs but is not written back.
- A project's build time: the example's load step takes 0.06 s and its whole build 2.5 s under a
  debug build on the release machine (indicative, not a measurement); a large application's is
  still to be read (ADR-035's "What the record does not settle").

**After the review** (the independent review of the slice and the integrator's rulings,
2026-11-19).

- **M1, no kernel global rebound.** `plan_roots` refuses an application's class or `#globals`
  entry naming a global the kernel binds — a class of the kernel or one of its `#globals`
  (`Transcript`, `Processor`) —, naming both; before, a `#globals` entry replaced the kernel's
  binding and a class named `Transcript` reached the boot. Under a project the session refuses a
  new class named like a bound global before effect.
- **M2, no override in effect.** An extension of a kernel class whose selector the class or a
  kernel superclass already defines is an override in effect, which D119's question 4 refuses
  ("refuse overrides until parcels give them a home"), as the integrator reads it: the build
  refuses it (the superclass chain; for a class-side extension the metaclass chain, then `Class`
  and its superclasses), and so does the session, with the reason `kernel`. An extension adds only
  a selector the class does not understand from the kernel; an application class's own methods
  override its kernel superclass's as any subclass does. This replaces the finding of departure 1,
  which left the rule as written; SECURITY.md, `docs/use/cli.md`, `getting-started.md`,
  `web-tools.md` and ADR-021's amendment say so.
- **m1**: departure 1 is pinned: the load step finds every method of the application absent from
  the image before it installs it, and fails the build otherwise; the report says how many it
  checked, which `tests/project.rs` asserts. **m2**: `ToolSessionTest` exercises the writer's filter
  for a kernel class another kernel package extends (`Behavior`, `*System`). **m3**:
  `read_project` resolves `#sources`' symbolic links and refuses a sources root outside the
  project, for the build and for `serve --project`'s grant alike.
- **n1**: the report names the boot's selector (`bootstrap` for a project whose packages define no
  class) and gives the load step's transcript a heading of its own. **n3**: a write removes the
  temporary files of a killed write once they are ten minutes old (a younger one may be another
  build's write in progress) and syncs the directory after the rename on POSIX. **n5**: `test
  --project` runs the tests an application adds to kernel test classes under its extension
  categories. **n6**: `Shape >> isSquare`'s comment corrected; Windows device names are no project
  names.
- **Left open.** **n2**: a `verify` mismatch cannot name the root that changed, since the image
  records one hash over both; a per-root hash would need a field of the image's header. **n4**
  (F.3's): an evaluation can recompile a kernel method under an application's extension category,
  which the session then takes for the application's: a save writes it and the next build refuses
  it as `already defined`; WS-MC1a's report of the changes made by evaluation is the place. **n6**:
  whether `examples/shapes`, which is the tests' fixture and shows several ManyTalk features at once
  (value classes, a `local` binding, an assign-once `var`), is simple enough for a first example is
  WS-CC2's to settle with the guide (D6); it stays as the fixture.

## Implementation notes of slice WS-MC1a (2026-11-20)

ADR-035 I's second slice and its largest: the MCP endpoint in the corpus, the workspaces and the
change journal's seam (C, D.5, E, J.9; the administrator's decisions D119 and D122). No carrier
runs the endpoint yet: WS-MC1b gives it standard input and output, WS-MC3 HTTP.

**What was built.**

- **`Mcp-Server`**, a new corpus package over `Json`, no dependency added (ADR-007's note).
  `McpEndpoint` is the transport-free handler: a carrier hands it each message
  (`receive:exchange:session:`, the HTTP exchange and the legacy session id `nil` under stdio) and
  it sends through the carrier's `send:exchange:`, one line of JSON each; `serveSlice` does its
  work between messages, and `serve:` is the loop over a queue of the host's lines that WS-MC1b
  runs it in. It runs in one process, whose are the Tasks of the workspaces' front processes.
- **Both eras** (C.2). A request whose `params._meta` carries
  `io.modelcontextprotocol/protocolVersion` is modern and needs
  `io.modelcontextprotocol/clientCapabilities` (else `-32602`); another version than 2026-07-28 is
  `UnsupportedProtocolVersionError` (`-32022`, `data { supported, requested }`); every modern result
  carries `resultType: "complete"` and `_meta`'s `io.modelcontextprotocol/serverInfo`, and the
  cacheable ones `ttlMs` and `cacheScope: "private"` — an hour for `server/discover` and the lists,
  0 for `resources/read`. `initialize` opens a legacy session (2025-11-25 or 2025-06-18; another
  requested revision is answered 2025-11-25) under the carrier's session key, `#stdio` for the
  stream; its requests carry no version and are answered in the negotiated revision's shape, with
  no modern field; `notifications/initialized`, `ping` and `mintLegacySession` (32 hex digits of
  operating-system entropy, for WS-MC3's `Mcp-Session-Id`) are the legacy half. A call is kept
  under `{ scope. id }`, its scope the legacy session or a modern HTTP request's exchange, so a
  `notifications/cancelled` cancels its own client's call alone; `cancelExchange:` is the modern
  HTTP cancel's entry and `endLegacySession:` the `DELETE`'s.
- **The tools** (E.1, E.2, E.10): `McpTools`, toolset 1 — `image_info`, `open_workspace`,
  `close_workspace`, `evaluate`, `inspect`, `release`, `transcript`, `list_packages`,
  `list_classes`, `find_class`, `describe_class`, `method_source`, `implementors`, `senders`,
  `class_references`, `export_tonel`, `classify_class`, `save_method`, `remove_method`,
  `remove_protocol`, `define_class`, `remove_class`, `define_package`, `remove_package`,
  `diagnostics`, `cancel_evaluation`, `collect_garbage`: 27 tools in a fixed order, each row the
  tool's schema (JSON Schema 2020-12, `additionalProperties: false`), its four hints
  (`openWorldHint` false) and its handler; `export_tonel` declares
  `_meta["anthropic/maxResultSizeChars"]` of 200 000. `run_tests` is WS-MC2's (a tool added keeps
  the toolset), `checkpoint` and the replays WS-RJ1's. An unknown tool is `-32602`; arguments
  that do not fit the schema are a tool execution error (`badRequest`), as MCP has input
  validation. A result is `structuredContent` with a text rendering, a source or Tonel text as
  plain text; a `ToolSession` error tag is a tool error with the tag, the text and, for a failed
  evaluation, the logical stack. The browsing and the code tools are answered by the endpoint's own
  `ToolSession` over an `McpReplyCapture`, at once in the endpoint's process; the workspace a call
  names is that session's origin for the call.
- **The resources** (E.7): `manytalk://image` and `manytalk://transcript` listed, the templates
  `manytalk://class/{name}` and `manytalk://package/{name}`; a resource that does not exist is
  `-32602` (modern) or `-32002` (legacy) with its `uri`. **The instructions** (E.9): 1 048
  characters without a project (its name is added when the host gives one), the toolset named.
- **The workspaces** (C.4; `McpWorkspace`, `McpChannel`): `open_workspace` spawns a Task whose
  process is named `session <n> mcp <name>` (`ToolSession class >> processNameFor:role:name:`) and
  runs a `ToolSession` made a workspace (`beWorkspace:named:`: the role `mcp`, the name, the origin
  — the handle) and durable (`serveAs:token:queue:control:`, its evaluator
  `session <n> evaluations`) over a channel of two `SharedQueue`s, with no listener and no grace
  period; the control cell has a fourth cell, the handle, from which the evaluator reads its
  origin. The handle is `w` and 16 hex digits of operating-system entropy, the name the caller's
  made safe (letters, digits, space, `-`, `_`, `.`, 40 at most) or the number. One call at a time
  is in a workspace's session, the rest queued; `close_workspace`, the bound (8, the least recently
  used idle one closed, else refused naming them) and the idle close (an hour) end the channel —
  the session retires once no evaluation runs, closing its evaluator — after handing the session
  the cancel of a running request, and cancel the front process if it has not ended within two
  seconds — without waiting for it: the endpoint's slices watch the closed workspaces
  (`serveClosing`), and a stop waits for them. A missing, unknown or closed handle is a tool error
  naming the fix. The session's number
  is the listener's next when one is given (`HttpServer >> reserveSessionNumber`).
- **Evaluate, cancellation, progress** (E.2, E.4, E.6): `eval.evaluate { source, arguments?,
  printLimit: 10 000 }`; `timeoutSeconds` (60 by default, at most 1 500, `timeoutMaximum:` for
  WS-MC3's 240) counts from the moment the call reaches the session and cancels the evaluation
  through the session's own request (`SessionRequest #cancelEvaluation`, once the evaluator
  recorded the pid), the reply a tool error `timeout` naming the limit; `notifications/cancelled`
  cancels the same way and nothing is sent for the request; a queued call is dropped. A call with a
  `progressToken` gets `notifications/progress` every 5 s while it evaluates, `progress` increasing,
  its message the seconds and the turn's steps (`RuntimeDiagnostics processes`). Every other
  workspace call has the default limit, 60 s: a workspace's evaluator records the pid of every
  request's turn (`ToolEvaluator >> recordingTurn:`) and its session cancels the running request,
  so an inspection whose `printOn:` never returns is cancelled as an evaluation is. The ping of the
  legacy era is answered; under 2026-07-28, which removed it, `ping` is a method not found.
- **The reports**: a reply to a call naming a workspace carries `changesElsewhere` — kind, class,
  side, selector, epoch, workspace, package — of every change record made since its last reply
  whose origin is not that workspace (C.4); every reply carries `notWritten`, the changes made by
  evaluation since the last reply, which `image_info`'s `changesNotWritten` lists until a save
  through the tools of the same method takes one off (F.3, D119 question 6 (b)) — a change an
  evaluation makes by its own `PackageManager apply:` is not written and is listed. The transcript
  (E.5): one subscription, a buffer of 64 KiB of numbered pieces (`McpTranscript`); evaluate's
  reply carries the latest 4 000 characters written meanwhile, by any process and so labelled,
  once, the characters cut before them counted, and `transcript { since }` answers pages of at most
  10 000 characters with the next cursor, so that a reply stays within E.6's bound (Claude Code's
  50 000 characters); each piece is handed to a carrier that answers `transcript:` (WS-MC1b:
  standard error). For the same bound a report lists the latest 20 changes, one per method or
  global, a gap always among them, and counts the rest, and `image_info` lists the latest 50.
- **`ToolSession`** (I's row): `eval.evaluate`'s `arguments` (`valueOf:with:`) and `printLimit`
  (`describe:printLimit:`, with `printStringSize`); the role (`role`, `tab` by default, in
  `session.attached`), the workspace's name and the origin. **The Processes view**: a row named
  `session <n> mcp <name>` shows `session <n> [mcp] <name>`, and an evaluation of it says so
  (`web/mt-processes.js`; `WebAssets` regenerated once).
- **The journal's seam** (J.9): `ChangeJournal` (`System`) is the one interface, `record:` of a
  `ChangeJournalEntry` value, a no-op until WS-RJ1 installs a recorder (`install:` an actor's
  reference or a `SharedQueue`'s; the tests install a queue). Its parties: `PackageManager >>
  apply:origin:filesFollow:throughTools:` after each apply that changed something, in its turn —
  the request, its target's prior state read before the apply (`priorStateOf:`, only while a
  recorder is installed), a sequence number of the manager's, one per change, which the
  `CodeChangeResult` carries (`sequence`), the epoch after it, the workspace handle and whether a
  files entry follows; the session — `applyCodeChange:` sends the tool's request
  (`apply:origin:filesFollow:ifRefused:`) with the origin and the flag, and
  `journalFilesOf:change:` records the files the writer wrote, an empty list included, under the
  change's sequence number —; every evaluation (`journalEvaluation:handles:outcome:printed:`:
  source, the number of handles, outcome, print string or failure text, before the reply and on a
  cancellation as the turn unwinds) and the test runs' entry point for WS-MC2
  (`journalTestRun:counts:outcome:`); and the endpoint, which records every change record the tools
  did not make as an `#installed` entry holding the record, and a `#gap` entry for records its feed
  missed. `SystemChange` gains `method` (the installed `CompiledMethod`), `origin` (the
  `ChangeJournal origin` binding of the building process: a workspace's evaluation and the
  manager's turn for a workspace's request run under it) and `tools` (`isThroughTools`: made in the
  manager's turn for a tool's request; an evaluation's own `apply:`, which carries its origin but no
  tool's flag, is not). The feed (`SystemChangeNotifier subscribeCountingGaps:`, 1 024 records)
  counts what it misses: `ServiceSubscribers` puts the count on it as an Integer gap mark in the
  records' place, before the next record and at every `flush`, so a record past its capacity is
  never lost silently — the gap is a `#gap` entry, each workspace's next report and the next
  reply's `notWritten` say that changes were lost and to re-read, and `image_info` counts them
  (`changesLost`). The endpoint counts its calls in flight (`callsInFlight`) and knows its quiet
  points (`quietPoints`, `lastQuietMillis`, `isQuiet`), and every reply waits for the feed drained,
  `SystemChangeNotifier flush`, the feed drained again and `ChangeJournal settle` — and a call that
  is not read-only for `Transcript flush` too. The stub of J.4's reader, `ChangeJournal
  attributionIn:`, tells the attributed files, the unattributed changes and the unmatched files
  entries.
- **`Json` parses over the text's UTF-8 bytes** (`Web-Server`): it read a `String`'s characters,
  whose `at:` is not constant-time once the text holds one beyond ASCII, so a long reply with an
  em dash parsed in quadratic time — 11.8 s for 136 000 characters on the release build, 0.45 s
  now. The endpoint parses every reply of its workspaces' sessions.
- **Tests**: `McpEndpointTest` (29 tests over `McpRecordingTransport`, in both eras: discovery,
  the version and metadata refusals, the legacy handshake and shapes, the tool table, the
  read-only profile, a workspace's evaluate, inspect and release, the block's arguments and the
  print cut, the handles' errors, two workspaces evaluating side by side with their Processes
  rows, the bound and the idle close, the client's cancel, two legacy sessions' equal ids, the
  timeout with progress, the code tools' change reports and the epoch rule, the changes not
  written, the transcript, the resources, the calls in flight, the journal's seam, its files
  pair, the crash case's attribution, the seam's structural test, serve:, and after the review a
  probe of 1 100 bindings and an install with every record journaled or counted by a gap, a feed
  of 16 records leaving a gap entry the replies report, an evaluation's own `apply:` not written,
  a reply within its bound, an inspection cancelled at its limit), and three new
  `ToolSessionTest` tests (`arguments` and `printLimit`; every evaluation's entry with its origin
  and the change records it carries; a code change's two entries under a sources writer).
  `Mcp-Server`, `Web-Tools`, `Web-Server` and `Kernel-Tests` (1 230 tests) pass on the release
  binary under both executors.

**Departures and decisions of the slice, each with its reason.**

1. *The files written are a second entry of the seam* (the integrator's ruling within D122,
   2026-11-20; J.9 amended). J.9 asked for the files in the manager's call; the manager's turn
   cannot ask the sources writer, whose turns ask the manager. The session that asked the writer
   records them, keyed by the change's sequence number — not its epoch, which a package change
   does not advance (m2 of the review) —, with the workspace handle, an empty list included;
   the manager's entry says `files #follow` when a files entry follows and an empty Array when none
   will (no sources writer, a direct `apply:`), so a `#follow` without its files entry is always the
   crash between the two, which J.4's reading treats as unattributed (`attributionIn:`, tested).
2. *The print string is cut by `ToolSession` at the endpoint's request* (`printLimit`): E.6 makes
   the cut the MCP layer's and I's row puts it in `ToolSession`; the endpoint asks for 10 000, so a
   print string of megabytes never crosses from the evaluator as a reply.
3. *The role is in the front process's name*, `session <n> mcp <name>`: the Processes view knows the
   other sessions by their processes' names alone, and `lifecycle.self` stays the lifecycle facts of
   §8.11.7 (its tests assert exactly name and priority).
4. *`save_method` needs the epoch of a method that exists in the MCP layer*: E.2 requires it, while
   `code.save` keeps it optional for the browser, whose page always sends it.
5. *One call at a time per workspace, in the endpoint*: E.4's "a second `evaluate` in a workspace
   waits for the first", extended to `inspect` and `release`, so a queued call is cancelled by
   dropping it; a call naming no workspace is never held up.
6. *Era edges*: a request without either era's marks is `-32602` (a legacy `ping` answered); a
   modern `ping` is `-32601`, 2026-07-28 having removed it; a modern
   request naming a legacy revision is `-32022`, the legacy revisions served through `initialize`
   alone; `resources/read` carries `ttlMs` 0, C.2's "none" read under 2026-07-28's rule that every
   cacheable result carries hints.
7. *The changes not written* list every direct-path change, whatever its package — a kernel
   method an evaluation recompiled among them (WS-AP1's open n4) — each with its package.
8. *`image_info`'s formats come from the host* (`host:`), since no primitive answers them; the
   release is the image's statement (`StagedConformance`) unless the host names it.
9. *A workspace's session gets no listener*: its `server.*` operations are the endpoint's, and it
   retires without asking a listener.
10. *Knobs for the tests*, `millisPerSecond:`, `progressIntervalMillis:` and
    `changeQueueCapacity:`: under `manytalk test`'s reference executor a sleep is virtual while
    `SystemClock monotonicMillis` is real.
11. *A Task an evaluation spawns outlives the evaluation's timeout and `close_workspace`* (m4 of the
    review): the cancel ends the evaluator's turn and the close its actor, but an independent child
    the evaluation spawned is its own; killing them would mean tracking every child of a turn, which
    the session does not, so the slice leaves it.
12. *A browser tab's Cancel… of a workspace's evaluation answers `notFound`* (m5 of the review):
    C.4 promises it, but a tab's `server.cancelEvaluation` of another session's evaluation goes to
    the listener, which holds no workspace. It becomes reachable with WS-MC1b's `--web-port`, whose
    listener must hand such a cancel to the endpoint.
13. *Legacy session keys* (n5 of the review): a carrier that hands no session key is the stdio
    stream's (`#stdio`); WS-MC3 mints an HTTP session's key (`mintLegacySession`) before it hands
    the `initialize`.
14. *A cancelled evaluation's entry* (n3 of the review) is recorded while its turn unwinds; with a
    recorder actor that parks the unwinding turn, the entry may be lost — WS-RJ1's recorder answers
    `record:` at once.

**Answered from "What the record does not settle"**: *a durable session without a listener* runs
`ToolSession`'s served mode unchanged over an in-image channel: with no listener its retirement asks
none, and with a grace period of 0 it retires once its channel has ended and no evaluation runs.

**Findings.**

- *The seam's boundary* (M2 of the review; the integrator's ruling within D122, J.9 amended). Every
  change made through the tools and the package manager passes the seam as a change, and an
  evaluation passes it as an evaluation, with its source and outcome, so that recovery offers it
  (J.4, J2 (a)). What an evaluation changes through a code-modification primitive announces nothing
  and is not itemized: `SystemDictionary >> primAt:put:` and `primRemoveKey:`, `Behavior >>
  primAddSelector:withMethod:` and `primRemoveSelector:`, `Behavior class >> primDefine:`, `Class >>
  primBind` and `primUpdate:`, `ValueClass class >> primNamed:fields:…`. WS-RJ1 detects such a
  change by comparing the code-modification epoch's advances with the entries it saw. Outside the
  test packages the corpus sends the method primitives only from `Behavior >>
  addSelector:withMethod:`, `removeSelector:` and `PackageManager`, `applyIn:` only from
  `PackageManager`, and the manager's
  apply requests only from `ToolSession >> applyCodeChange:` (`testTheSeamHasNoSecondPath`).
- *An evaluation can uninstall the recorder or bind another origin* (n4 of the review): within D.1's
  threat model, since evaluation is remote code execution by design; `SECURITY.md` says so.
- `ScheduleScript`'s checkpoint holds its first arrival alone: two evaluations held at once need
  two checkpoints (`holding:and:until:`).

## Implementation notes of slice WS-MC1b (2026-11-20)

ADR-035 I's third slice: `manytalk mcp`, the stdio host of the endpoint WS-MC1a put in the corpus
(C.1, C.3, D.2, J.9; the administrator's decisions D119, D122 and D127). C.3 is amended above as
built.

**What was built.**

- **The command** (`crates/manytalk/src/mcp.rs`, `docs/use/cli.md`): `manytalk mcp [--project <dir>
  [--kernel <dir>] | --image <image>] [--web-port <n> --token-file <file>] [--trace-file <file>]
  [runtime options]`, and `manytalk mcp --list-tools`. Standard output carries the endpoint's
  messages alone, one per line; the build's messages, the Transcript and the command's own notes go
  to standard error.
- **The front and the body** (J.9). The front holds what outlives an image: the project's lock, the
  removal of the leftover temporaries, the termination signals and the line channel. The body
  (`mcp::body`) builds the image afresh, loads it, grants the sources root and the channel, and
  serves until the channel's input ends, then stops; it knows nothing of the lock, the signals or
  the process that started it, so that WS-RJ2 runs it unchanged as a child whose channel is the
  pipe pair to its parent (its standard input and output again). Its host loop updates
  `HostProgress` at every slice's end — the phase (starting, building, loading, serving, stopping,
  stopped), the slices that ended and when the last did, the heap's collections — for J.6's
  watchdog, which reads it from another thread; whether a collection is *in progress* needs a flag
  of `mt-heap`'s that WS-RJ2 adds, since only the host loop's thread holds the heap.
- **The channel** (`crates/manytalk/src/channel.rs`; C.3 as amended): a reader thread queues the
  lines, each without its line end, blank lines skipped, a line over 1 MiB (the HTTP body's bound,
  D.3) dropped and answered as a parse error; a writer thread writes each message with a line feed
  and flushes, so that a slow reader never holds up the interpreter, and a message holding a line
  end is refused. The input ends at the end of standard input, at once on a signal (the queued
  lines dropped: the client has gone), or when the output's reader went away. The image reaches the
  channel through two host primitives, `stdioReadLine` and `stdioWriteLine` (`SystemStdio` in
  `Web-Server`, beside the other host primitives' wrappers; `corpus/Web-Server/PRIMITIVES.md`; rows
  of the interpreter's table), which every other command refuses.
- **The image's side** (`McpStdio`): the host evaluates `McpStdio sourcesDir:applicationPackages:
  webPort:host:` in a fresh process — the sources writer over the grant, with `--web-port` the
  listener sharing it — and re-arms that same process with the carrier's `serve`, so that the
  endpoint and its workspaces are that process's (the endpoint is process-owned). `serve` runs
  `McpEndpoint >> serveInbox:` — the loop of `serve:`, over any inbox that answers `isEmpty` and
  `next`, here the carrier itself — and stops the listener after the endpoint's stop. The host's
  words for `image_info` (release, formats, transport, project, sources root, and a `note` when
  `--project` named a directory without `project.st`) are a literal of the setup.
- **The lock** (C.3): `File::try_lock` on `<dir>/build/mcp.lock` — `flock` on POSIX, `LockFileEx`
  on Windows —, held for the process's life, the file holding the pid. (Since slice WS-K35 the
  Windows lock is held on `mcp.held` beside it, so that the pid stays readable: see that slice's
  notes.) A second start is refused,
  exit 1, naming the holder; a lock whose holder is gone is free, since the system released it with
  the process, and taken over, the gone pid named. A clean stop clears the pid and unlocks; the file
  stays, since removing it while another start opens it could leave two holders of two files.
- **The leftover temporaries**: `.<name>.writing-<pid>-<n>` in the sources root and its package
  directories, removed when the writer is gone and each named on standard error; a live writer's
  (another command's write in progress) stays, and so does one whose writer cannot be told. The
  liveness is read without a foreign call: `/proc/<pid>` on Linux, `ps -p` on macOS, `tasklist` on
  Windows (WS-MC4 verifies that arm).
- **The stop** (C.3, D127): the end of standard input, `SIGINT` and `SIGTERM`, the signals caught by
  `mt_platform::on_termination` (`signal`, its handler one atomic store; ADR-007's note of
  2026-11-20). The host loop reads the channel's end every 20 ms slice; the endpoint closes every
  workspace, its evaluation cancelled, and withdraws its subscriptions; the carrier stops the
  listener; the host drains the `Transcript` service, lets the writer finish, removes the token
  file, clears the lock and exits 0 — within 350 ms of a signal, 5 s of the end of input, else exit
  1. Measured by `tests/mcp.rs` on the release machine with the debug binary, an evaluation running:
  133 ms after `SIGINT`, 119 ms after `SIGTERM` (indicative, not a measurement).
- **`--list-tools`** (H.5): the tool table of a fresh image, `tools/list`'s definitions under the
  profile `all`, one JSON object a line in the table's order (`McpStdio class >> toolListing`), for
  WS-CC1's `tools/plugin_check.py`.
- **`--web-port` and `--token-file`** (C.3, D.3): the listener on 127.0.0.1 on the agent's image,
  sharing the sources writer; the URL with the page's token written to the file alone, created
  afresh with mode 0600 on POSIX, removed at a clean stop; standard error names the file. The two
  options go together, since standard output cannot carry the URL. The MCP token and
  `--mcp-token-file` stay WS-MC3's.
- **`--trace-file`**: every line in and out copied to a file readable by its user alone, after the
  milliseconds since the start and the direction, for the facts this record leaves unconfirmed
  (below) and for reports.
- **Tests.** Rust: `channel.rs`'s five (lines and the end, an overlong line, a signal's end, the
  writer, a broken output) with the trace, `mcp.rs`'s six (the setup literal, a temporary's pid, the
  leftovers, the lock, the progress, the token file), the parser's, `mt-platform`'s signal test;
  `tests/mcp.rs`, nine over the built binary and real pipes — a scripted client in both eras with
  the Transcript on standard error and every line of standard output a JSON-RPC message, a parse
  error, a project locked with its leftovers removed and a second start refused naming the holder,
  a code change written to the project's sources and a kernel override refused, a lock a gone
  process left taken over, a directory without `project.st` served as the kernel image without a
  lock, `SIGINT` and `SIGTERM` while an evaluation runs (exit 0, the Transcript drained, the lock
  released and taken again by the next start), `--list-tools` deterministic, and `--web-port`: the
  token file's mode, a tab's `server.cancelEvaluation` of a workspace's evaluation answered
  `evaluationCancelled` to the MCP client, the workspace going on, the file removed and the token on
  neither output. Corpus: three `McpEndpointTest` tests (a long transcript text read to its end;
  `image_info` counting the gap its own reply reports; a tab's cancel handed to the workspace's
  session) and one `HttpServerTest` test (the listener's side of that cancel).

**The two notes of WS-MC1a's re-check, both fixed.**

1. *`image_info`'s `changesLost` read 0 in the reply whose `notWritten` reported the gap*: the tool
   now settles — the feed drained, `SystemChangeNotifier flush`, the feed drained again, the journal
   settled — before it builds its information, and `manytalk://image` drains the feed the same way.
2. *A transcript piece over 10 000 characters was cut and its tail never read*: `McpTranscript`
   keeps a longer text as several pieces of at most `pieceLimit` characters (10 000, the transcript
   tool's page), each numbered, so that every page takes whole pieces and the cursor never passes an
   unread tail.

**m5, a tab's Cancel… of a workspace's evaluation** (WS-MC1a's departure 12): routed. Under
`--web-port` the endpoint gives the listener a queue for its cancels (`HttpServer >>
adoptMcpCancels:`) and announces each workspace with its session number and control cell
(`addMcpWorkspace:control:`, `removeMcpWorkspace:`). A tab's `server.cancelEvaluation` of a pid no
connection runs reaches `cancelMcpEvaluation:`, which puts the pid on that queue when an announced
workspace's control cell holds it — `#cancelled`, `#busy` when the queue is full, else `#notFound`
—, and the endpoint, the workspace's request queue's one producer, hands the cancel to the
workspace's session (`takeBrowserCancel:`), which cancels its own evaluation as a tab's session
does (ADR-011 C.5): the MCP call's reply is the tool error `evaluationCancelled`, the workspace and
its objects going on. Each queue keeps one producer and one consumer.

**Departures and decisions of the slice, each with its reason.**

1. *The image takes the lines; the host does not hand them into a queue* (C.3 amended). The first
   draft's push, between two executor slices, would compile a doit or spawn a process per message,
   whose order the executor does not promise; a read primitive the carrier calls between its slices
   keeps the order, costs a primitive call per line, and is the same seam under a supervisor.
2. *The Transcript reaches standard error through the host's transcript device*, not through the
   carrier's `transcript:`: the device sees every piece as the `Transcript` service writes it, even
   while the endpoint's process is busy; the carrier answers `send:exchange:` alone.
3. *The setup and the serving share one process, re-armed* (`Interpreter::start_send`): the host
   writes the token file between the two, and the endpoint, process-owned, must be made in the
   process that serves it.
4. *The stop's limits*: 350 ms after a signal, inside Claude Code's 500 ms to `SIGKILL`; 5 s after
   the end of input, which Windows overtakes at 300 ms without loss (F.5). A stop overtaken exits 1;
   the lock is the system's and needs no clean stop to be released.
5. *`--trace-file`* is an option of this slice's: the facts below need what Claude Code sends, and
   a shell wrapper around the command would take the signals Claude Code sends the server.
6. *`--web-port` requires `--token-file`*: the URL has nowhere else to go.
7. *Unhandled errors' reports* go to the `Transcript` service, as under `serve` (ADR-021 D.5), so
   that the endpoint's buffer and standard error both show them.
8. *`MCP_TOOL_TIMEOUT` and the idle windows* are untouched: the endpoint's limits are WS-MC1a's.
9. *WS-MC2's `TestCase beServed`* is sent from `McpStdio >> serve`, before the endpoint serves:
   added at WS-MC2's merge, the second of the two (the integrator's coordination of 2026-11-20).

**What the record does not settle, read by the administrator's Claude Code session.** Whether
Claude Code sends a `progressToken` and whether progress keeps a call from idling (E.4), and how
its v2 runtime probes a dual-era stdio server: unconfirmed until the administrator runs the
session the slice prepared (its steps, kept outside the repository, use `--trace-file`); no agent
ran Claude Code (H.5).

**Findings.**

- On Windows `LockFileEx` keeps another process from reading the locked file, so a refusal there
  names "another process" rather than the pid (WS-MC4). Settled by slice WS-K35 (2026-11-22): the
  Windows lock is held on `mcp.held` beside `mcp.lock`, which holds the pid unlocked; a refusal
  names the pid there as on POSIX.
- MCP's stdio binding gives standard error to logging, and a client may keep it in its logs: the
  Transcript, and so whatever an evaluation prints, may reach them (SECURITY.md says so).

**After the review** (the independent review of the slice and the integrator's rulings,
2026-11-20).

- **M1, a line over 1 MiB ended the session**: its place in the queue was an empty text, which
  `stdioReadLine` answered as the end of the input. The queue now keeps a place of its own for it,
  the primitive answers the line's length — a SmallInteger, never the end's empty ByteArray —, and
  the carrier has the endpoint answer `-32700` naming the bound (`refuseOversizeLine:`) and reads
  on. Tested over the binary: an oversize line, then a request that is answered.
- **m1, the channel was the whole image's**: an evaluation could write a forged response or a
  `sampling/createMessage` to the client, or take one of its requests. The host records the serving
  process at the grant and admits no other to the two primitives (`HostSettings::channel_owner`, a
  new `Host::admits` asked by `mt-interp`'s `host_operation` before effect). Tested over the
  binary; SECURITY.md and `corpus/Web-Server/PRIMITIVES.md` state the rule.
- **m2, an unread standard error held the image up**, and a closed one ended it with 141 before the
  clean stop: `crate::output::divert_stderr` sends every `err!` and `errln!` of `manytalk mcp` to a
  writer thread through a queue of at most 1 MiB, dropping and counting what does not fit, and
  stops writing when the reader went away. A line after a Transcript piece that ended none begins
  a line of its own (n3). Tested over the binary with 3 000 Transcript lines, standard error unread
  and closed.
- **m3**: `ps` and `tasklist` read a pid as gone only when they say so plainly; a failing or denied
  reading is alive, and `/proc` counts only where `/proc/self` exists.
- **m4**: the signals are caught before anything else, and the start reads the channel's end
  between its steps and in the setup's slices; C.3 says which steps run to their end. Tested.
- **n1** (reading): a tab is told `#cancelled` once the pid is on the endpoint's queue; if the
  evaluation ended meanwhile, or the workspace's request queue was full, the endpoint drops the
  cancel without a word — the evaluation it named is over or will be cancelled by its own limit.
- **n2**: J.9's paragraph names what WS-RJ2 adds to `HostProgress`.
- **n3**: the usage lines, `docs/use/cli.md` (`--image`, `--trace-file`, status 141 never `mcp`'s),
  the roadmap, the README and `docs/understand/architecture.md`.
- **n4**: `--token-file` and `--trace-file` replace only an empty file or one the command wrote
  there; anything else is a usage error. `--list-tools --project` builds under the project's lock.
- **n5**: a debug build has a second for its stop after a signal, which the tests run under load; a
  release build still 350 ms.

## Implementation notes of slice WS-MC2 (2026-11-20)

ADR-035 I's row for WS-MC2: tests in the running image (E.3), the MCP tool `run_tests` with its
progress, cancellation and bound (E.2, E.4, E.6), and the journal's seam for a test run (J.9).

**What was built.**

- **`TestRunner`'s additions** (`SUnit`; E.3's "TestRunner gains the selection and the limit"):
  - *the selection*: `TestRunner class >> testClassesIn:` (the concrete `TestCase` subclasses of
    the packages named, every package for `nil`, each the class its name is bound to, sorted by
    name) and `casesOf:selector:` (their tests, narrowed to one selector, sorted by
    `TestCase >> qualifiedName`, `Package.Class>>selector`, as `manytalk test` sorts them);
    `runCases:` runs such a list;
  - *the limit*, `limitMillis:clock:`: a watchdog `Task`, which holds only the test task's
    `CancellationCapability`, sleeps the limit on the clock and cancels the test; the test is
    recorded as an error naming the limit and the run goes on. Without a limit a parked test still
    parks the runner;
  - *the hygiene*, `beHygienic`, `test.rs`'s in the image:
    - before each test, `RuntimeDiagnostics resetLevelZeroPredictor`;
    - after it, a schedule script the test installed is uninstalled, the fault-injection scope
      cleared, the change journal's recorder the test found put back if the test replaced or
      removed it (M1 of the review), and `Transcript flush`;
    - the test's script is known by identity (m1 of the review): the scheduler numbers every
      install, `ScheduleScript >> install` records that number with the installer bound in its
      process (`ScheduleScript class >> installer:during:`, a `DynamicBinding` the test's processes
      inherit), and the runner binds a token of the test's around the test's spawn. A script
      installed before the test, or by another process meanwhile, stays;
    - the cleanup runs on every exit, from the spawn on (m4): a cancelled runner first cancels
      the test's task and the watchdog and awaits both (a wait in a cleanup is no cancellation
      point), then keeps the hygiene, all before its own process ends;
  - *the hooks*, `whenStarting:` (the case, its index, the count) and `whenEnded:` (the case, its
    outcome, message, stack and milliseconds);
  - *the stack*: the fork's handler writes the logical stack a failure or an error was signalled
    from into a shared cell as text — the frames from the signal outward to the test's
    `performTest`, the signal's own and `TestCase`'s assertion frames left out, at most 20.
- **Two primitives** (`corpus/PRIMITIVES.md`), where the image had no way (E.3's last sentence):
  `scheduleInstalled` (`ScheduleScript class >> installedSerial`, the installed script's number or
  `nil`; `isInstalled` reads it) and `faultClear`
  (`RuntimeFaultInjection class >> clearScope`, `Interpreter::clear_fault_scope` as `test.rs`
  calls it, answering whether a governor was installed). `ScheduleScript class >>
  uninstallInstalled` shares `scheduleUninstall`, which never read its receiver.
- **The schedule scripts' skip**: `TestCase`'s `var` class variable `Served`, set by `beServed`,
  read by `isServed`, set and restored by the tests through `served:`; `runSchedule:during:` skips
  with E.3's reason before it installs anything. `WebTools`' two serving entries mark the image
  served once the port is bound; `manytalk serve` runs one of them. `manytalk mcp`'s entry,
  `McpStdio >> serve`, marks it before the endpoint serves (departure 8).
- **`ToolSession`'s `test.run`** `{ package?, class?, selector?, kernel?, timeoutMillis? }`:
  - *where it runs*: an evaluator operation, run in a turn of the durable session's evaluator.
    `ToolEvaluator >> runTests:id:` records the turn's pid as an evaluation's, so the session's
    own cancel, `server.cancelEvaluation` and a Processes view's Cancel… end it. The front process
    forwards the request with `application`, the application's package names, since the evaluator
    holds no sources writer to ask;
  - *the selection*: by default the application's packages' test classes (B.4); a package or a
    class names its own; a selector narrows the classes selected; `kernel` true adds every
    package's;
  - *the run*: `TestRunner isolated beHygienic limitMillis: (10 000 by default) clock:
    SystemClock`, under `ChangeJournal origin` bound to the session's origin;
  - *the answer*: `{ passed, failed, errors, skipped, selected, listed, unlisted, limitMillis,
    millis, tests: [{ name, outcome, message, stack, millis }], note? }`, at most 1 000 tests
    listed — each one that did not pass, then the passes that fill the list, in run order —, a
    message cut at 1 000 characters;
  - *the journal*: one `#testRun` entry per run through `journalTestRun:counts:outcome:`, its
    source the selection's arguments as JSON, its outcome `#succeeded` once the run ended,
    `#cancelled` as a cancelled run unwinds, `#failed` when the runner itself raised;
  - *the progress*: a workspace's evaluator writes the tests done, the tests selected, the
    running test's name and the counts so far into the control cell's fifth to eleventh cells (the
    cell grew from four to eleven). The endpoint clears them before it sends a run.
- **The MCP tool `run_tests`** (`McpTools`, after `remove_package` as E.2 lists it; toolset 1, 28
  tools; kind `#workspace`, no hint true, the read-only profile leaving it out):
  - *the limit*: `timeoutSeconds` is the limit of each test, 10 by default and at most the
    transport's `timeoutMaximum`. The call's own deadline is that limit and 30 s
    (`testsMarginSeconds`), counted from the request's arrival in the session and again from each
    test's end (`McpCall >> extendDeadline`), never past the cap of the whole run
    (`testsCapSeconds`, the transport's `timeoutMaximum` by default: E.4's bounds, below the
    client's windows; m3 of the review). A run its cap ends, a runner that stops answering, and a
    run cancelled by `cancel_evaluation` or from a Processes view are answered with a tool error
    saying which, whose `partial` carries `{ done, selected, passed, failed, errors, skipped }` as
    the evaluator wrote them; the client's own cancel is answered with nothing, as E.4 says;
  - *the progress*: for a request with a `progressToken`, when more tests are done and the interval
    passed, `notifications/progress { progress: done, total: selected, message: "n of m tests
    done; running Package.Class>>selector" }`;
  - *the cancel*: the client's cancel and `close_workspace` go through WS-MC1a's path (the
    evaluator records every request's pid);
  - *the bound* (E.6): the reply lists its tests within 24 000 characters of JSON, each failure
    before the passes, and its text spends at most 10 000 characters on the tests that did not
    pass, the rest counted as unlisted.
- **Tests** (both executors, the release binary):
  - *`TestRunnerTest`*, 9 new legs over `TestRunnerLimitFixture`:
    - the selection;
    - the limit, with no watchdog left;
    - the hooks;
    - the hygiene: an earlier script kept, a script another process installed meanwhile kept,
      the journal's recorder put back, and the Level 0 reset and the fault clear once a test
      (`TestRunnerHygieneProbe`);
    - a cancelled run leaving no process behind;
    - the served skip;
  - *`McpEndpointTest`*, 10 new legs over `McpRunTestsFixture` and the recording channel:
    - a run in both eras;
    - the default selection under a project, the application's packages' tests, forwarded to the
      evaluator by name;
    - the refusals and the empty default;
    - the armed run: a failure with its stack, a test ended at its limit while the run goes on,
      progress while it parks, a test that changes the image under the hygiene, the `#testRun`
      entry, the bound;
    - a client's cancel leaving no process of the run behind;
    - the served skip;
    - the bound over a thousand tests;
    - `kernel` true;
    - the deadline's renewal and cap (`McpCall`);
    - the cap ending a run with its partial counts;
  - *`ToolSessionTest`*, 2 new legs: a run with its journal entry, and the refusals.

  The tests that install a journal recorder or a script put back what they found (M1, m1).
  The corpus suite: 1 938 tests, 1 808 passed and 130 skipped under both executors. The slice's
  legs pass under both executors, under the debug binary with either Level 0 form,
  under `barrier-verify` with `MANYTALK_GC_STRESS=10000` (reference, 15 workers,
  `--gc-compact always`), where the limits are real time and leave room for the slower builds,
  and in a served image (the four classes of the slice's tests run in the image with
  `TestCase beServed`: 157 passed, 21 skipped). In a served image the whole corpus does not come
  out green: kernel tests that need `manytalk test`'s fresh process per test fail there, as E.3's
  "what it is not" says.

**Departures and decisions of the slice, each with its reason.**

1. *Naming a package or a class selects the kernel's tests too.* E.3 says they run "only when one of
   their packages is named or `kernel` is true"; naming a class is read as naming its package: the
   caller asked for exactly those tests. A selector alone narrows the default.
2. *An empty default is an answer, not an error*: without a project the application has no
   packages, and the reply says what to name (`note`); a name that selects nothing is `notFound`.
3. *The limit's clock is the caller's.* `SUnit` cannot name `SystemClock`, since `Web-Server`
   requires `SUnit`, so `limitMillis:clock:` takes it. The watchdog sleeps on the scheduler's
   clock: real time in a served image (`serve` and `mcp` sleep on the monotonic clock) and under
   `--parallel`. Under `manytalk test`'s reference executor it is virtual, and the limit ends a
   parked test there but not a test that spins without parking, as virtual time does not pass
   while something runs.
4. *A failure is recorded at its handler, not at the fork's settlement.* The fork's handler records
   the exception's `FailureDescription` (`FailureDescription of:`, the encoder a settlement runs)
   in the shared cell and returns, the test's `tearDown` run on the way; the runner records it with
   `TestResult >> recordDescription:for:`, as `recordOutcome:for:` records a failed outcome. The
   outcome stays data, a safe description. The reason: an unhandled exception's report (§8.3) goes
   to every session's Transcript in a served image, once for every failing or skipped test. A
   handler outside the test never sees an exception of a scope's body, whose boundary turns it into
   a `ScopeFailure` first (checked), so §10.8 is unchanged.
5. *Only a script the test installed is uninstalled* (m1 of the review): a script installed before
   the test began, or by another process meanwhile — another workspace's evaluation's — is not the
   test's to lose. Hence `scheduleInstalled` answers the install's number and `install` records
   the installer's token. The fault governor is cleared after every test, as `test.rs` clears it,
   whoever installed it (n5): it exists only in a fault-injection build, and only for the extent of
   a block, so clearing it disturbs another process's injection only while a test runs beside it,
   within D.1's threat model. The Level 0 reset is the runtime's too (n6): before every test it
   starts the predictor afresh for every worker, every workspace's evaluations included, which
   changes no reference semantics.
6. *Progress only at a test's end*: MCP's `progress` must increase, so a test that runs long sends
   nothing meanwhile. The deadline it meets is its limit and the margin.
7. *`test.run` from a browser tab*: reachable over the protocol, no Tests view (E.3). For a tab's
   session `EvaluatorRequest >> isTestRun` makes a run cancellable as an evaluation and keeps a
   detached session from retiring, while `isEvaluation` stays `eval.evaluate`'s. A run answered
   after a reload is dropped: no `eval.completed`.
8. *`manytalk mcp` marks the image served in its own entry*: `McpStdio >> serve` sends `TestCase
   beServed` before the endpoint serves, since with `--web-port` the host sets the listener up
   through `WebTools serverOn:`, not through the serving entries. The integrator's ruling (2026-11-20): whichever of WS-MC1b
   and WS-MC2 merged second added the send; WS-MC2 did, at its merge.
9. *The journal's recorder is the run's, not the test's* (M1): a test that uninstalls the recorder
   or installs its own would turn the journal off, or into its queue, for every workspace; the
   hygiene puts back the one the test found. While the test runs, entries other workspaces make go
   to the test's recorder, which is lost with it.
10. *A cap and partial counts* (m3): a run renewed per test could outlast Claude Code's call limit
    (H.2's 1 560 s) or idle windows, which would end it with nothing; the cap is E.4's bound for
    a whole call, and the partial counts are what a stopped run can still say. The partial counts
    are the counts, not the tests' messages: the stopped turn answers no list.
11. *The cancel window* (m4): the test's spawn and its watchdog's are inside the cleanup's
    `ensure:`. A cancel delivered inside `Task class >> execute:` itself — at its
    `Checkpoint reach: #childAccepted`, after the child exists and before it answers the task —
    still leaves that one test running, as no corpus code can mask a cancel.

**Findings.**

- `Context >> printOn:` fails for a block's activation: `Context >> selector` sends `selector` to a
  `CompiledBlock`, which has none. The slice's stacks read the home method's selector, as
  `ToolSession >> selectorOfFrame:` does; the method itself is left to its stream.
- What a test leaves in the live image stays there, as E.3 says: the method
  `testChangesTheImageWhenArmed` installs is reported as not written and journaled as `#installed`
  with the workspace's handle, since the run's tests inherit the origin. A `Task` or an actor a
  test spawned outlives its test, as WS-MC1a's departure 11 says of an evaluation.
- E.3's hygiene reaches no further than `test.rs`'s: global state, class-side `var` bindings and
  actors are the test's own to restore.
- A test whose cleanup parks or loops (n1) wedges its workspace's evaluator: the runner's own
  cleanup awaits the test's task, a wait no cancel interrupts. The workspace's call meets its
  deadline and is answered, while its evaluator stays busy until `close_workspace` cancels the
  front process, as an evaluation whose cleanup never ends does.
- Departure 4 changes no output of `manytalk test`, no count of the gates and nothing
  `tools/gc_checks.py` reads: `test.rs` runs `runCase` itself, not `TestRunner` (n7). A kernel
  test's own child processes still report their unhandled exceptions, in a served image to every
  session's Transcript.
- A script installed through `ScheduleScript >> primInstall:checkpoints:orders:` directly, not
  `install`, records no installer, so the hygiene never attributes it to its test and it stays
  installed after the test.
- The cap of a whole run counts from the moment the call reaches its workspace's session
  (`McpCall >> markSent`), as the per-test deadline does: a call queued behind another in its
  workspace waits outside it.
- The limit stated where it is used: `run_tests`' description, `docs/use/web-tools.md` and the
  CHANGELOG say that kernel tests need `manytalk test`'s fresh process and that their failures
  in a live image are expected (the re-check of the review: in a served image `Kernel-Tests` reads
  872 passed, 40 failed, 3 errors, 95 skipped).
- The kernel's tests add no authority beyond D.1's (n8): what they change in the kernel shows as
  changes not written and `#installed` entries. A cancel that arrives inside the journal's call
  loses the run's entry, as it loses an evaluation's (n9).

**WS-K31: progress named a test that had ended** (2026-11-21). WS-K29 saw
`McpEndpointTest>>testRunTestsReportsEachOutcomeTheLimitProgressAndTheHygiene` fail in 3 of 6 runs
of `manytalk test --filter McpEndpointTest --parallel --level0` on the release machine, on main's
binary as on its own, with "Assertion failed". The assertion is the leg's `progress anySatisfy:`,
a notification naming `testParksWhenArmed` as the running test while it parks, and the defect was
the runtime's, not the test's assumption: E.4 says progress reports "the tests done of those
selected, with the running test's name".

- *The cause* (confirmed by a copy of the leg naming each assertion and printing the messages
  sent, and by the leg below): the evaluator wrote the count of tests done, the control cell's
  fifth cell, in the runner's `whenEnded:`, and the next test's name, the seventh, only in the next
  `whenStarting:`. An endpoint slice between the two paired the new count with the ended test's
  name ("2 of 5 tests done; running …testFailsWhenArmed") and, since progress follows only a new
  count, nothing named the parked test while it ran. At the first test the count 0 was written
  before the name, and the first notification could name none. Nothing of the limit, the
  watchdog, the hygiene's Level 0 reset or the progress interval is involved, and Level 0 is not
  needed: it is one of the delays that widen the window, with the worker count and the machine's
  load.
- *The rates* before the fix, the leg alone over seeds (a seed a repetition under the parallel
  executor), on the administrator's Linux machine, which was not quiet (load average 20 to 50 of its
  128 logical processors); its limits are real time there as on the release machine, and the
  window is a few dozen sends, so the rate depends on the machine and its load: `--parallel
  --level0` (127 workers) 6 in 130 seeds, `--parallel` 4 in 100, `--workers 63 --level0` 2 in 100,
  `--workers 31 --level0` 2 in 100, `--workers 15 --level0` none in 130, `--workers 15` 4 in 100,
  `--workers 4 --level0` 1 in 100, `--workers 1 --level0` 7 in 100; under the reference executor
  none in 300 seeds, with `--level0` none in 330. The class's own runs, as WS-K29 ran them, failed
  in 1 of 38 there (1 of 18 under `--workers 15 --level0`, the copy's ten among them, none of 10
  under `--parallel --level0` and of 10 under `--parallel`), against 3 of 6 on the release machine.
- *The fix*: `ToolSession >> noteTestsDone:counts:next:` writes the counts so far, then the name of
  the test the run takes next (nil after the last), then the count; `noteTest:index:of:` writes the
  tests selected and the name before the first count. The endpoint reads the count first and the
  name after it (`McpEndpoint >> serveTestRun:`), and each cell access is one linearizable event
  (`SharedStorage`, §3.3), so a count it reads is never paired with the name of a test that ended
  before it. Between one test's end and the next one's start the name is the next test's, a moment
  early. The partial counts of a stopped run are unchanged.
- *The test*: `McpEndpointTest>>testRunTestsProgressNamesTheTestThatRunsNext`, over
  `McpRunTestsFixture class >> slowNames:` — each case's `qualifiedName` sleeps 20 ms first, a
  delay wherever the run names a test, between one test's end and the next start among them —:
  every notification that k of the five tests are done names a test that had not ended when the
  count was written, the (k + 1)th or a later one, since the endpoint reads the name after the
  count and the run may go on between the two reads, or, past the first count, none, as the run
  may end between them; the first count names a test. (Its first form asked for the (k + 1)th
  alone, which the fix does not promise: the review's m1, a stall of 100 ms between the two reads
  failing it in 5 of 5 runs, and in 10 of 10 seeds under either executor here. The present form
  fails in 10 of 10 seeds under the reference executor and under `--parallel --level0` without the
  fix and under each of two mutations of it — the count written before the next name at a test's
  end, the first count before the first name —, and passes in 10 of 10 with the fix, that stall
  included.) Before the fix the first form failed in every seed, 20 of 20 under the reference
  executor, under `--parallel` and under `--parallel --level0`; after it, it passed in 50 of 50
  under each of these and `--workers 1 --level0`. The leg WS-K29 saw failed in none of 300 seeds
  after the fix under `--parallel --level0`, `--parallel`, `--workers 1 --level0`, the reference
  executor and the reference executor with `--level0`, and of 200 under `--workers 63 --level0` (at
  the rates before, about 14, 12, 21 and 4 failures were due); the class's runs passed 10 of 10
  under `--parallel --level0` and under `--parallel`.
- *On the release machine*, after WS-Z3r's holds (15 workers, the same binary for both images):
  under `--parallel --level0` the class's runs failed in 2 of 8 on main's image and in none of 8
  with the fix, and the leg alone in 6 of 50 seeds before and none of 50 after; the new leg failed
  in 5 of 5 seeds before the fix under the reference executor and under `--parallel --level0`, and
  passed in 30 of 30 after it under both.

## Implementation notes of slice WS-MC3 (2026-11-21)

ADR-035 I's row for WS-MC3: Streamable HTTP for the endpoint, the MCP token of its own, `Host`
and `Origin` on every route, the read-only profile's boundary (C.5, D.3, D.5, D.8, E.4, E.6; the
administrator's decisions D119 and D122). C.5 and D.3 are amended above as built; ADR-008 carries
the amendment this record lists.

**What was built.**

- **The command** (`crates/manytalk/src/serve.rs`, `cli.rs`, `docs/use/cli.md`): `manytalk serve
  [--token-file <file>] [--mcp [--mcp-token-file <file>] [--mcp-tools all|read]]` beside the
  existing options, `manytalk mcp --mcp-tools all|read`, and `manytalk mcp header (--token-file
  <file> | --port <n>)`. `--mcp-token-file` and `--mcp-tools` without `--mcp` are usage errors.
- **The tokens** (D.3, J.9). `manytalk serve` makes both, 16 bytes of operating-system entropy each
  (`mt_net::entropy::session_token`), before it loads the image, and hands them to the setup doit
  as literals (a compile error names a line and a column, never the source; `Tokens`' `Debug`
  shows neither): the tokens' making is apart from the image's body, as WS-MC1b kept the channel,
  so that WS-RJ2's supervisor can hold them across children. The page's token is printed on the
  serving line as before and, with `--token-file`, written with the URL to that file; the MCP
  token is written alone to `--mcp-token-file`, by default `~/.manytalk/tokens/<port>.mcp.token`
  (`std::env::home_dir`), never printed. Both files are created afresh, mode 0600, a directory the
  command makes for them 0700 (`DirBuilderExt`), written before the serving line so that a script
  that read the line finds them, removed at a clean stop and at a start that fails, and replaced
  only when empty or written by manytalk (WS-MC1b's n4 rule, a third kind `Written::McpToken`).
  Standard error names the MCP token's file once. The listener is still bound by the image, in the
  setup doit; the adopted listener is WS-RJ2's (J.6).
- **The route** (`Web-Server`). `HttpRequestHandler` knows the bound port and checks, on every
  request, that `Host` names `127.0.0.1:<port>` or `localhost:<port>` (the name in any case), else
  `403`; on `/ws`, an `Origin` other than the server's own, `403` before the token; on `/mcp` (with
  an `HttpMcpRoute`, a value carried through `HttpListenerSpec` into the listener actor and every
  connection task: the MCP token's text, the endpoint inbox's reference, the exchange class)
  `Origin`, then the MCP token as `Authorization: Bearer` in constant time (`401` with
  `WWW-Authenticate: Bearer`), then the method (`GET` `405` with `Allow: POST, DELETE`). Each token
  opens its own routes alone, since each route compares its own. The listener's `stop` puts the end
  of serving on the inbox, never waiting (`HttpServer >> endMcp`).
- **The exchange** (`McpHttpExchange`, in the connection task): the body read (1 MiB at most, the
  handler's bound), its refusals before anything is handed on — not JSON `400` `-32700`, a batch or
  a response `400` `-32600`; a modern request (its `_meta` names a revision, or its
  `MCP-Protocol-Version` header a modern one) whose `MCP-Protocol-Version`, `Mcp-Method` or, for
  `tools/call`, `resources/read` and `prompts/get`, `Mcp-Name` (its `=?base64?…?=` form decoded) is
  missing, not visible ASCII or not the body's, `400` with `HeaderMismatch` (`-32020`); a legacy
  request after `initialize` without `Mcp-Session-Id` `400`, an `MCP-Protocol-Version` not served
  `400` —, then an `McpHttpItem` (a value: kind, an exchange id of 16 hex digits of entropy, the
  text, the session, the reference of a reply queue of the task's own, the era) on the inbox, and a
  wait on the reply queue, polling the socket every 20 ms (`NetSocket >> hasClosedWithin:`). The
  response is a JSON object whose status follows 2026-07-28 (`-32601` `404`; `HeaderMismatch` and
  `UnsupportedProtocolVersionError` `400`; else, and in the legacy era always, `200`), or, once a
  notification comes before it and `Accept` takes `text/event-stream`, an event stream
  (`HttpResponse class >> eventStreamHeadFor:`: `X-Accel-Buffering: no`, no length, the connection
  closed at its end) of `event: message` and one `data:` line each. A notification is `202`,
  `DELETE` `200`, a session the endpoint does not hold `404`.
- **The carrier** (`McpHttp`, in the endpoint's process). The setup doit `McpHttp serveOn:
  assetsDir:sourcesDir:applicationPackages:pageToken:mcpToken:profile:host:` makes the sources
  writer, the listener with the route and the inbox (`SharedQueue new: 64 producers: #many
  consumers: #one`), marks the image served, and answers `{ carrier. reference. url }`; `serve.rs`
  re-arms that process with the carrier's `serve`, as `manytalk mcp` does, so that the endpoint and
  its workspaces are its own, and the host loop, at the listener's end, gives the endpoint's
  process the grace to close every workspace (a failure there exits 1). The carrier hands each
  message to the endpoint under its scope — an `initialize` under a key it mints
  (`mintLegacySession`), whose id goes on the reply queue before the response; a later legacy
  message under its session, `#unknownSession` for one the endpoint does not hold
  (`hasLegacySession:`); a modern one under its exchange —, holds what the endpoint sends during
  that `receive:` so that the order holds, and puts every message for an exchange on its reply
  queue, never waiting: a full queue, or one whose task is gone, drops what comes. A modern
  client's closed stream comes as `#cancel` (`cancelExchange:`); a legacy client's leaving as
  `#gone`, which cancels nothing. A failure of the endpoint inside one `receive:` ends that
  exchange alone (`#ended`); a failure of the carrier stops the listener, so that no request waits
  on an endpoint that is gone.
- **The endpoint** (`McpEndpoint`): a carrier that answers `send:exchange:final:` is told which
  message ends an exchange; one that answers `abandon:` which exchange's call its client gave up (a
  legacy `notifications/cancelled`, the end of its session), so that the task waiting for it ends
  without a reply; `hasLegacySession:`; `httpTimeoutMaximum` (240 s), which the carrier sets
  (E.4: `evaluate`'s limit and `run_tests`' cap). `McpStdio` takes a profile
  (`sourcesDir:applicationPackages:webPort:profile:host:`); `WebTools` takes the page's token
  (`spawnListenerOn:assetsDir:sourcesDir:applicationPackages:token:`).
- **Tests.** Corpus: `HttpServerTest` three new legs (the Host rule on every route and both names,
  the `/ws` Origin rule, each token on its own routes with `401` and `WWW-Authenticate`, `GET /mcp`
  `405`, no `/mcp` without a route) and its requests naming the test's port; `McpHttpTest`, five
  (the exchange's refusals over a `MemorySocket`, eight `HeaderMismatch` cases, the Base64 sentinel,
  the carrier's scoping of legacy sessions and modern exchanges over a real endpoint, a legacy
  cancel ending its exchange with `#ended`). Rust: `tests/serve.rs`, six legs over real sockets —
  both eras with the header checks, the legacy session, `404`, `DELETE`, the token refusals both
  ways, `Host` and `Origin` and `manytalk mcp header`; an event stream of progress and then the
  response, and a closed stream cancelling its request so that the workspace's next evaluation
  answers at once; a legacy cancel leaving another session's request of the same id untouched; the
  read-only profile's boundary; a workspace surviving its session's end and a new session, its
  inspected object with it; the default token file under a scratch home, `--token-file`, the
  modes, a foreign file refused —; the existing legs' requests name the port; `cli.rs`'s parser
  tests, `serve.rs`' doit and token tests. On the administrator's Linux machine: `tests/serve.rs`
  26 legs, `tests/mcp.rs` 12, `tests/cli.rs` 4 and the binary's 86 unit tests pass (debug), and
  the corpus tests of `Web-Server`, `Web-Tools` and `Mcp-Server`, 266, pass on the release binary
  under both executors; under the debug binary with `--parallel` and 127 workers 12 of them meet
  the 10 s limit of a test, as 12 of main's 258 do there. On the release machine the browser
  checks of the release gate's step 4 (`tools/browser_legs.py`, all 15 legs, the release binary
  over a fresh image) pass under the `Host` and `Origin` rules: the page names its server and its
  WebSocket upgrades carry the page's origin. After the review's fixes (below), on the release
  machine: `tests/serve.rs` 27 legs, `tests/mcp.rs` 12, `tests/cli.rs` 4 and the binary's 88 unit
  tests pass, the corpus's 268 under both executors (release), and the browser checks' 15 legs
  again.

**Departures and decisions of the slice, each with its reason.**

1. *The inbox has many producers* (C.5 amended): the connection tasks put their exchanges on it
   themselves, not through the listener's turns, each of which waits up to 250 ms in its accept;
   the listener stays a producer for the end of serving. `AtomicSharedQueue` (ADR-019 H.3) runs the
   producers' side in transactions; the reply queues keep one producer and one consumer.
2. *A JSON object until a notification comes* (C.5 amended): the server chooses per request
   (2026-07-28), and a response's status (`404`, `400`) needs the response before the head.
3. *The order of the checks on `/mcp`*: `Host`, `Origin`, the token, the method, the headers. D.3
   says the token is read "before anything else (the `Host` check apart)" and that `Host` and
   `Origin` "make a rebinding page fail before the token is read"; both refusals are `403` and
   neither tells anything of the token. D.3 amended.
4. *`Host` names the port*: `127.0.0.1` alone is refused, as D.3 writes it; browsers and the
   repository's tools send the port, and the tests now do.
5. *`manytalk mcp header --port <n>`* beside `--token-file` (D.3 amended): a project's committed
   `.mcp.json` then names no home path.
6. *`--mcp-tools` on `manytalk mcp` too*: D.5 offers the profile on both transports.
7. *The legacy era's edges*: a request after `initialize` without `Mcp-Session-Id` is `400`, one
   naming a session the endpoint does not hold `404`, `DELETE` `200` or `404` (2025-11-25's
   rules); the `Mcp-Session-Id` header is named on the `initialize`'s response alone. A legacy
   disconnect cancels nothing (C.5); its `notifications/cancelled` ends the waiting `POST` without a
   reply, as its revision lets a cancelled request go unanswered.
8. *Bodies need `Content-Length`*: a chunked body is not read (the handler's reading), and is
   answered as no JSON (`400`).
9. *`Mcp-Param-*` headers*: no tool declares `x-mcp-header`, so none is recognised or required.
10. *An exchange waits 15 minutes at most* for its reply (`longestWaitMillis`), far beyond every
    call's bound (E.4), so that a task never outlives an endpoint that stopped serving.
11. *`serve --token-file` keeps the serving line*: D.3 says the page's token is printed once on it
    "as it is"; the file is for a script.
12. *The listener is still bound inside the image's setup doit* (`McpHttp serveOn:…`, as
    `WebTools spawnListenerOn:…` binds it), not apart from the image's body as J.9 asks of the
    listener's setup (m6 of the review): binding it in the front needs the primitive by which the
    image adopts a listener it did not bind, which J.6 and J.9 give WS-RJ2. The tokens are apart
    already. What WS-RJ2 changes: the front binds 127.0.0.1:`<port>` once and hands the listener's
    handle to each child; the setup doit takes that handle instead of a port
    (`HttpServer >> adoptListenerHandle:`, which the listener actor's init turn already uses); the
    port, known in the front from the start, names the MCP token's default file, which the front
    then writes before the child starts; the doit's tokens stay the front's.

**After the review** (the independent review of the slice and the integrator's rulings,
2026-11-21: no majors; m1 to m4 fixed before the merge, m5, m7, n2, n5 and n7 fixed as small,
m6 and the notes recorded).

- **m1, `DELETE /mcp`'s token check was untested**: `HttpServerTest` now refuses a `DELETE`
  without the MCP token, with the page's and with a wrong one (401).
- **m2, a stop removed whatever was at its token file's path**: with one `--mcp-token-file` for
  two servers, the first's stop removed the second's live file. A token file is now removed only
  while it is still the file this process wrote, holding its token (`mcp::OwnFile`: the content,
  and the device and inode on POSIX; `mcp --token-file` too), and one path for both tokens is
  refused. Tested by a unit test and a `tests/serve.rs` leg with two servers sharing the file.
- **m3 and m4, the logging proxy of the administrator's session** (kept outside the repository):
  it now watches its client's socket and closes its upstream connection when the client closes,
  so that a closed request is cancelled through it as without it; it logs as their lengths every
  header whose name holds authorization, cookie, token, secret, key or auth, and every query
  value, replaces every token of `~/.manytalk/tokens/` wherever it appears, and creates its log
  0600. Checked against a throw-away server.
- **m5, an exchange that ended without a reply closed with no HTTP response**: a call its client
  cancelled (a legacy `notifications/cancelled`) is now answered 202 with no body, one waiting at
  the end of serving 503 and one the endpoint failed on 500, both with JSON-RPC's internal error
  (-32603) and the request's id; a stream begun just ends. Tested in `McpHttpTest` and the legacy
  cancel's leg.
- **m6** is departure 12 above.
- **m7, a body over 1 MiB was answered before the `Host` and token checks**: the handler now reads
  the head, refuses by `Host` — and on `/mcp` by `Origin`, the MCP token and the method — before
  it reads any body, and answers an oversize body on `/mcp` 413 with -32700, as `manytalk mcp`
  answers an oversize line. Tested.
- **n2**: the documents say the checks come once the head is read, before any body. **n5**: the new
  legs' failure messages show no token (`redacted`). **n7**: `docs/use/cli.md` names `prompts/get`.
- *Recorded, not changed.* **n1**: a client that half-closes its connection after its request is
  taken for gone (under the modern revision, its request cancelled); the clients in view close
  only to cancel. **n3**: the listener's end of serving is dropped when the endpoint's inbox is
  full; the host's grace then ends the endpoint with the process. **n4**: a legacy session lives
  until `DELETE` or the server's stop — a small dictionary each; an idle bound is a follow-up.
  **n6**: Ctrl-C ends `serve` at once and leaves the token files, so `mcp header --port` prints a
  dead token until the next start on that port, and a process that took the port meanwhile would
  receive a client's requests (SECURITY.md says so); catching `SIGINT` and `SIGTERM` in `serve`, as
  D127 lets `manytalk mcp` do, would change `serve`'s documented Ctrl-C and is left for the
  administrator's word. `serve --project --mcp` takes no project lock (C.3's lock is
  `manytalk mcp`'s): a `manytalk mcp` and a `serve --mcp` may serve one project at once, each
  writing its sources; a follow-up. (Both halves are resolved by slice WS-MC3b, below: D134, and
  the lock taken.)

**What the record does not settle, read by the administrator's Claude Code session.** Whether
Claude Code expands a credential variable as empty in a remote server's headers, whether its debug
logs record a helper's headers, and whether it sends a `progressToken` and progress keeps a call
from idling over HTTP (D.3, E.4): unconfirmed until the administrator runs the session the slice
prepared (its steps, kept outside the repository, put a logging proxy that shows each header's
length, never a token, between Claude Code and the server); no agent ran Claude Code (H.5). Until
then the bounds of E.4 stay, and SECURITY.md treats a debug log of an attached session as holding
the MCP token. Which shell runs a helper on Windows and the token directory's ACL there are
WS-MC4's.

**Findings.**

- `Host: 127.0.0.1` without the port, which `tests/serve.rs` sent, is refused now: a script that
  talks to `serve` by hand must send what a browser sends. A tunnel that forwards another local
  port to the server's (an SSH `-L 9000:127.0.0.1:8765`) is refused too, since the browser then
  names port 9000: forward the same port number.
- A `401` carries no OAuth metadata (`resource_metadata`): a client that tries OAuth discovery after
  a `401` reads `/.well-known/…`, which answers `404`; the session reads what Claude Code does.

## Implementation notes of slice WS-MC3b (2026-11-21)

WS-MC3's follow-ups (its review and re-check, the integrator's brief kept outside the repository):
the administrator's decision D134 of 2026-11-21 ("Remove files on signal (Recommended)"), the
re-check's m8 and its three nits, and the second half of the review's n6. C.5 and D.3 are amended
above as built; ADR-007 carries the note D134 asks for.

**What was built.**

- **D134, `serve`'s token files on a signal** (D.3, C.5; `crates/manytalk/src/serve.rs`,
  `crates/mt-platform/src/signals.rs`). Before the first token file is written — the page's under
  `--token-file`, the MCP token's under `--mcp` — the command starts a watcher thread and then
  installs D127's handler, which stores the signal's number and sets a flag (two atomic stores).
  The watcher looks at the flag every 10 ms; once it is set, it removes the files this process
  wrote and still holds — each only while it is still the file written, its content and its
  device and inode (`mcp::OwnFile`, the review's m2) — under the files' lock, which it holds to the
  end so that no file is written after, and ends the process as the signal ends one that does not
  catch it (`mt_platform::end_by`: `signal(sig, SIG_DFL)`, then `/bin/kill -<SIG> <pid>` run as a
  process; should the process outlive that by 2 s, it exits 128 + the signal's number). Nothing
  else is done — no clean stop, no message —, and the parent reads the status it read before:
  "ended by `SIGINT`" (a shell's 130), "ended by `SIGTERM`" (143). The handler leaves a signal the
  process started ignoring ignored (`on_termination_unless_ignored`: `SIG_IGN` first, the handler
  only when the answer was not `SIG_IGN`). Without a token file nothing is caught.
- **m8, the quadratic read** (`corpus/Web-Server/NetSocket`). The buffer is a `ByteBuffer`, made at
  the first read, whose bytes `position` to `limit` are read and not consumed: a chunk is copied
  once behind them; when it does not fit they slide to the buffer's front if they and the chunk
  take at most half of it, else they move into a buffer twice as large (or as large as needed), so
  every byte is copied a bounded number of times on average; a consumed run is answered by the
  primitive copy `byteArrayFrom:to:`. A count longer than a chunk beyond what is buffered — a body,
  a WebSocket payload — is read by `readLong:timeout:`: the buffered bytes, then chunks of at most
  64 KiB straight from the connection, never more than the count, kept as they arrive and copied
  once into one `ByteBuffer` of the count when the last has arrived (one chunk that holds them all
  is answered as it is), so that its memory follows what arrived (the review's m1, below). The
  other callers of `fill:`: `readUntilDoubleCrlf:`
  (heads; bounded by 16 KiB, quadratic in its chunks before) and `next:timeout:`'s short counts
  (the WebSocket frames' headers, masks and payloads up to a chunk) go through the same buffer; the
  WebSocket message's assembly (`ByteWriter`, doubling) and `MemorySocket` were linear already.
  **Bodies off `/mcp`**: every other route takes no body, so `refusalBeforeBody:` answers any
  method but `GET` 405 and a `GET` that declares a body (a `Content-Length` other than 0, a
  malformed one among them, or a `Transfer-Encoding`) 400, before a byte of it is read.
- **The nits.** `Content-Length: abc` on `/mcp` is 400 with JSON-RPC's parse error (it was 413);
  the 413's message is the error's own text, `Parse error: request body larger than 1048576 bytes
  (a message is at most 1 MiB)`, where `Exception >> description` gave the class's name, `Parse
  error: Error (…)` — the head's 400 took the same fix (`messageText`); the WS-MC3 record's line
  of 103 characters is rewrapped.
- **n6's second half, the project's lock** (C.3, C.5). `serve --project --mcp` takes
  `<dir>/build/mcp.lock` as `manytalk mcp --project` does, before it builds and before any token
  file is written; `mcp::ProjectLock::take` names the command that holds it in its notes, and its
  refusal names both commands. In the administrator's two-session case — a second Claude Code
  session in the project — the second session attaches to the running server over HTTP and shares
  its image (one process, one lock); a session configured for stdio is refused at once naming the
  server's pid, as a second `manytalk mcp` is, and so is a second `serve --project --mcp`. So one
  MCP endpoint writes a project's sources, over either transport.
- **Tests.** Corpus: `NetSocketTest`, four (counts across chunks, the slide, the doubling, heads
  across chunks with an empty head and bytes left behind), fed through `append:` with no network;
  `HttpServerTest`, a new leg (a route without a body refusing a declared one unread, eight cases)
  and the 413/400 texts in `testAnMcpRequestIsRefusedBeforeItsBodyIsRead`. Rust: `signals.rs`' test
  checks the stored number and the names; `tests/serve.rs` five legs — `SIGINT` and `SIGTERM` each
  to two servers sharing one `--mcp-token-file` (the first's signal removes its page file and leaves
  the second's live MCP token, which still opens `/mcp`; the second's removes both; each status
  equal to that of `/bin/sleep` ended by the same signal; no token on an output; where the
  environment ignores the signal, the server is checked to ignore it too); a `SIGINT` ignored from
  the start (a background job of `/bin/sh`) leaving the server serving and its files in place, and
  `SIGTERM` then removing them (the shell's `wait` reading 143); a 1 MiB body on `/mcp` answered
  within 180 s (16 s in a debug build on the release machine), an 8 KiB one reaching the endpoint
  intact, and `GET` and `POST` heads declaring 512 KiB answered at once; four WebSocket frames that
  declare 16 MiB and send 16 bytes holding no memory for what has not arrived (the review's m1);
  `serve --project --mcp` holding the lock against a second `serve --project --mcp` and a `manytalk
  mcp --project`, both refused naming its pid before they build, the clean stop releasing it. On the
  release machine: `tests/serve.rs` 33 legs, `tests/mcp.rs` 12, `tests/cli.rs` 4, the binary's 88
  unit tests and `mt-platform`'s 35 pass (debug); the corpus tests of `Web-Server`, `Web-Tools` and
  `Mcp-Server`, 273, under both executors (release); and the browser checks' 15 legs
  (`tools/browser_legs.py`).

**Windows** (the brief's question). Nothing is caught there, as D127 decided for `manytalk mcp`:
Ctrl-C in a console ends `serve` at once through the console's default handler, with exit status
`0xC000013A` (`docs/learn/getting-started.md`), and leaves the token files, as `SIGKILL` does elsewhere.
Catching it needs `SetConsoleCtrlHandler`, a foreign function of `kernel32` that D127's scope
("nothing is added on Windows") does not hold: recorded for the administrator's word, WS-MC4's
Windows window being where it would be verified. The next start on the port replaces a default MCP
token file meanwhile.

**Departures and decisions of the slice, each with its reason.**

1. *A watcher thread, not the host loop*: a signal ends the process at once wherever the main
   thread is — the image's build or load, the start's doit, a long slice, the clean stop's grace —,
   as it did before D134; the host loop sees nothing of it. Its look every 10 ms is the only cost.
2. *The status by `/bin/kill`*: D134 says "exits as it does now", and a process a signal ends
   reports the signal, not a code; `exit(130)` would change what a parent reads (a shell prints 130
   either way, `waitpid` does not). Sending the signal again needs `kill` or `raise`, foreign
   functions D127 did not approve, so `end_by` runs `/bin/kill` as a process, as `mcp.rs` runs `ps`
   for a pid, after `signal(sig, SIG_DFL)`, D127's own function.
3. *An ignored signal stays ignored* (found while testing): a background job of a non-interactive
   shell starts with `SIGINT` ignored, and `serve … &` in a script went on serving through a
   `SIGINT`. Catching it there would end such a server where it did not end before. Between
   `SIG_IGN` and the handler a signal is ignored for an instant; before the first file is written,
   so nothing is left behind by it.
4. *The lock's pid stays on a signal*: the watcher removes the token files alone; the system
   releases the lock with the process, and the next start names the gone holder as it takes the
   lock over — as after a `manytalk mcp` that was killed.
5. *`SIGHUP` is not caught* (D134 names `SIGINT` and `SIGTERM`): a terminal closed under a server
   ends it at once and leaves its files, as before. Recorded for the administrator.
6. *`serve --project` without `--mcp` takes no lock*: the brief's scope is the MCP endpoint. The
   browser alone writes the project's sources too, so a browser-only `serve --project` beside a
   `manytalk mcp --project` is still two writers of one project; taking the lock there changes
   `serve --project`'s behaviour (WS-AP1) and is the administrator's word. Nor does `serve` remove
   the leftover temporaries `manytalk mcp`'s front removes under the lock, as before.
7. *No copy primitive*: the reads stay corpus code. A byte copied by `replaceFrom:to:with:
   startingAt:` costs about 0.55 µs in a release build and 14 µs in a debug one on the release
   machine (512 KiB: 0.28 s and 7.9 s), linear now; a primitive copy into a `ByteBuffer` would make
   it a matter of microseconds but is a kernel primitive of another stream's, a follow-up if wanted.
   `ByteWriter >> contents` copies byte by byte too, where `byteArrayFrom:to:` would do.

**After the review** (the independent review of the slice and the integrator's ruling,
2026-11-21: no majors; merge after fixes, m1 fixed, not recorded).

- **m1, a buffer of the declared length** (`readLong:timeout:`): the first version allocated the
  count before any of it arrived, so that after a WebSocket upgrade a frame declaring 16 MiB held
  16 MiB while its read waited (10 s a read, longer for a peer that trickles; the reviewer's eight
  connections took the server from 41 to 201 MiB), and a `POST` to `/mcp` 1 MiB; both need a
  token. The chunks are now kept as they arrive and copied once into the count's buffer when the
  last has arrived. The reviewer proposed a buffer that starts at 64 KiB and doubles; the kept
  chunks bound the memory alike and copy each byte once where the doubling copies it about twice,
  half the cost of a debug build's 1 MiB. Tested by the footprint leg above (96 MiB more for its
  four frames before the fix, 16 KiB after) and the 1 MiB leg (0.55 s in a release build, as
  before).
- **n1**: when `/bin/kill` cannot run, `end_by` exits at once with 130 or 143, an exit code a
  parent's `waitpid` tells from the signal; its rustdoc, `docs/use/cli.md` and `SECURITY.md` say so,
  and the rustdoc's timing is the code's (at once when the signal was not sent, two seconds after
  one that was). **n2**: `SECURITY.md` says that Ctrl-C in a Windows console removes no file.
  **n3**: `docs/use/web-tools.md`'s row of a body above 1 MiB is gone; a head above 16 KiB is listed as
  what it gets, the connection closed unanswered (the head's `NetError` ends the connection, as
  before the slice). **n4**: the ignored-signal leg stops its server in a guard when an assertion
  fails, the lock leg bounds its refused commands, the long-body leg removes its image. **n5**: the
  rustdoc lines of 117 and 154 characters are rewrapped.

**Findings.**

- Indicative times on the release machine under other slices' load (not measurements): before, a
  128 KB body on `/mcp` took 16 s and a `GET` head declaring a body waited the 10 s of the body's
  read and closed unanswered; after, 128 KB in 0.08 s, 512 KiB in 0.28 s, 1 MiB in 0.56 s (release
  build), the `GET` answered 400 in 0.01 s. A signal ends the server within about 40 ms.
- A head above 16 KiB is answered with nothing: the head's read signals a `NetError`, which ends
  the connection unanswered — older than the slice; a `431` would need the head's error told apart
  from a network failure.
- A request refused before its body is read leaves the body unread, and the close that follows may
  reset a connection whose client is still sending, so that client may see the reset before the
  answer; on the loopback every test read its answer. This holds on `/mcp` since WS-MC3's m7.

## Note (ADR-033 slice WS-FC1, 2026-11-22): J1 (d)'s save and the frozen code region

Under `--gc-frozen-code on` (ADR-033 stage C; on by default from slice WS-FC4, D136) a session's
load lays the image's code out in a region no collection copies, and a heap with the region does
not save (`ImageError::FrozenRegion`, ADR-033 G.5). J1 (d)'s save of the running image at M10
therefore thaws the region first — its live objects copied back as the semispace's, the image
format unchanged, the next load forming a fresh region (G.5, G.7: the re-form at a save). An
application project's code is in the image `build` makes, so `mcp --project`'s load freezes it;
its recompiles leave the replaced methods in the region as floating garbage within the region's
words (G.6), which slice WS-FC3's re-form reclaims, and WS-RJ1's recovery installs into the
ordinary heap.

## Implementation notes of slice WS-K35 (ADR-035 C.3, D.3; 2026-11-22)

On branch `ws-k35` from main 5eb7ee1d (the integrator's message of 2026-11-22, 12:00): two of the
three Windows-only defects slice WS-W1 found on the administrator's Windows machine; the third, the
sliding compaction's, is in ADR-034's notes of the slice.

**The project's lock on Windows** (C.3; WS-MC1b's lock, WS-MC3b's for `serve --project --mcp`).
`File::try_lock` is `LockFileEx` on Windows, a mandatory lock over the whole file: while it holds,
no other open of the file reads it. So the pid in `build/mcp.lock` was hidden: a second start named
"another process" (WS-MC1b's finding, left to WS-MC4), and three tests failed there with os error
33 — `mcp::tests::the_lock_is_held_once_and_released`, `mcp.rs`'s
`a_project_is_locked_its_leftovers_removed_and_its_changes_written` and `serve.rs`'s
`serve_project_mcp_takes_the_projects_lock`.

- *Chosen*: on Windows the system's lock is held on `build/mcp.held` beside `mcp.lock`
  (`mcp::HELD_FILE`), and `mcp.lock` holds the pid unlocked, opened and written by the holder alone
  once the lock is its, through a handle it closes at once and opens again at the clean stop to
  clear it (the slice review's m1: a holder that kept it open for writing left it readable only to
  readers that let a writer share the file — `Get-Content`, `type` and std, not .NET's
  `File.ReadAllText`, which failed "being used by another process"). A refusal reads it and names
  the pid, a lock a gone process left is taken over naming the gone pid, the clean stop clears the
  pid and unlocks, and both files stay (removing one while another start opens it could leave two
  holders). macOS and Linux are unchanged: `flock` on `mcp.lock`, the pid inside. std alone, no
  foreign function (ADR-007).
- *Not chosen*: a lock over a byte range past the pid — std's lock covers the whole file, and
  `LockFileEx` with an offset would be a new foreign function; the pid in a file of its own beside
  a locked `mcp.lock` — it moves the pid on Windows alone, so the documents and the tests that
  read `mcp.lock` would need a Windows branch, where keeping the pid in `mcp.lock` on every system
  keeps them as they are.
- A refusal that reads `mcp.lock` while the holder rewrites it may read it empty and name "another
  process", as on POSIX; and one that reads it between a new holder's lock and its write — a few
  microseconds — names the pid a holder that crashed earlier left there (the review's n2; on
  POSIX too). WS-MC1b's finding is settled by this slice (marked there).
- A build before the slice and one after lock different files on Windows (`mcp.lock`, `mcp.held`),
  so the two do not exclude each other on one project (the review's n3); no release has the lock
  (0.5.0 predates it), so only builds of main between WS-MC1b and this slice meet the case.
- *Tests* (the review's n4):
  `mcp::tests::on_windows_the_lock_is_on_mcp_held_and_the_pid_file_is_closed` (Windows alone: a
  second open of `mcp.held` cannot lock it; `mcp.lock` opened sharing reading alone, as .NET opens a
  file, reads the pid, and another handle locks and unlocks it; the clean stop clears it), and
  `mcp.rs`'s `a_killed_holders_lock_is_taken_over_naming_it` (every system: a real holder killed,
  its pid left in `mcp.lock`, the next start taking the lock over naming it, after the test could
  take the system's lock itself — `LockFileEx`'s documentation lets the release of a killed
  process's lock lag its end).

**The token files' test** (D.3). `serve.rs`'s `the_token_files_and_the_header_helper` set `HOME`
for its commands, but `std::env::home_dir` reads `USERPROFILE` on Windows: the server wrote
`~/.manytalk/tokens/<port>.mcp.token` into the real profile, the test failed (os error 3) and the
file stayed (WS-W1 removed the three its runs left). `manytalk_at_home` sets both for the test's
three commands. The other tests were checked for the pattern: this is the only one that relies on
the home; every other `serve --mcp` names its `--mcp-token-file` under the test's directory, and
`mcp --web-port` its `--token-file`.

**Results** (the administrator's Windows machine, ws-k35 at 15b8b944; data). The three lock tests
and the token test pass; `cargo test -p manytalk` 217 passed, none failed; no `.manytalk` in the
profile after the runs. `scripts/check.sh` there passed its four lanes, its binaries run alone, the
image suite under both executors and LevelZero's legs; in its quiet tail the image suite under
`barrier-verify` at 15 workers and `MANYTALK_GC_STRESS=10000` failed one test,
`ToolSessionTest>>testCollectsGarbageOnRequestWithThePauseAndTheHeapBeforeAndAfter` ("Expected
1396 but was 1397"): its last assertion reads the collection count unchanged after a refused
request, and under GC stress at 15 workers a collection may fall between — not this slice's code,
which none of the suite's heaps reaches. The same suite passed on main in WS-W1's run and twice
more at 15b8b944 (1 828 passed each), so the test's race is left to its own follow-up.

## Implementation notes of slice WS-RJ1 (2026-11-24)

J.9's row for WS-RJ1, the image side (J.1 to J.8; the administrator's decision D122: J1 (d), J2
(a), J3 (b), J6 (a), J7): snapshots and the change journal, units, `checkpoint`, recovery with
its offered entries and replays, the rewind's detection and `rewind_image`, the journal read as
untrusted data, owner-only files. The plugin part — the hooks file, `/manytalk:rewind-image`, the
skills' recovery units — waits for WS-CC1's merge. Begun 2026-11-24 09:40; these notes 10:37.

**What was built.**

- **The host's half** (`crates/manytalk/src/journal.rs`, with `journal/json.rs`, a strict JSON
  reader and writer, and `journal/read.rs`, the validation and J.4's walk; standard library only,
  ADR-007). Under `<project>/build/journal/`: `journal.jsonl`, `units/<n>.json` (each Tonel file's
  path, SHA-256 and size), `store/<sha256>` (contents kept once) and `previous/1` to `previous/4`
  (the sessions before; five kept, J.8), every directory 0700 and every file 0600 on POSIX, a link
  where a directory or the journal is expected refused, the journal opened once at the start and
  appended through that handle. The format is version 1 (`"format":1` in every manifest and in the
  start's record); the lines' fields are those `read.rs` checks.
- **Sessions.** A start that finds no journal, or one ending with `stop`, begins a new session:
  the old one rotated, the store keeping what a kept manifest or recovery names, sequence numbers
  from 1, units from 0, a session id of 16 hexadecimal digits of entropy. A start that finds a
  journal **without** its `stop` — a crash, a kill, a stop that did not finish — continues that
  session (same id, numbers going on) after recovering it to its last closed unit; a torn last
  line is set aside, and so is everything from a line that does not validate (`journal.rest-<ms>`),
  so that nothing is appended after it. *Since 2027-01-01* `image_info` and the first reply say how many whole lines lie
  there and where (`linesSetAside`, `setAsideIn`): until then standard error alone did. `manytalk mcp --project` and `serve --project --mcp` open
  the journal before their build (`journal::open_for`); `rewind_image` is a recovery within the
  session.
- **Six host primitives** (`corpus/Web-Server/PRIMITIVES.md`; `SystemJournal`), the CLI host's as
  `stdioReadLine` is, external effects, refused in a transaction: `fileAppend` (one line, confined
  to the journal, `sync` 0 or 1, capped at 256 MiB), `sourcesSnapshot` (a unit's manifest; every
  file hashed, the store filled, the manifest renamed into place, a unit's manifest never
  overwritten), `sourcesCompare` (J.7), `sourcesWritten` (the hash of this process's last write of
  a file), `journalRecovery` (the start's record: path, cap, size, next seq and unit, the session's
  id and state, a recovery's report, a rewind's pending call) and `journalEntry` (an offered entry's
  lines, read at their offsets and validated again). The host follows every `fileWrite` into the
  sources root — its hash noted before the write starts, kept when it succeeded —, which is what
  `sourcesCompare` compares against and `sourcesWritten` answers.
- **The recorder** (`McpJournal`, `Mcp-Server`): the actor the endpoint spawns and installs as
  `ChangeJournal`'s recorder, answering `record:` once the line is appended (J.3's durability),
  syncing a unit's close and the stop, translating the manager's sequence number into the line's
  `seq` so that a files entry repeats its code change's, closing the journal 64 KiB below its cap
  with a `journalClosed` line (every reply and `image_info` then say that recovery is down to the
  snapshots). Every line: `seq`, `session`, `time`, `unit`, `kind`, `workspace`, `writer`, `epoch`
  and its kind's fields. `ChangeJournalEntry` gained `#unitClosed`, `#recovered`, `#stop`, `note`,
  `since` (an evaluation's epoch at its start) and `writer`.
- **Units** (J.5). Unit 0 closes at the start with the intent `start` (`recovered` after a
  recovery); `checkpoint { backgroundTasks?, intent?, label? }` arms an end intent — one with
  background tasks holds it — and the unit closes at the next quiet point when anything was
  journaled since: the snapshot in the sources writer's turn (`SourcesWriter >> snapshotUnit:`),
  then the `unitClosed` line with the manifest's hash, the intents and the label (its first line,
  80 characters). `checkpoint` answers no content, only `structuredContent`.
- **Recovery** (J.4). The host restores the files (item 1: a file whose hash the image wrote after
  the unit, or that a later recovery restored, is restored from the store; any other is kept and
  copied into the store; a file the image made after the unit is moved into the store and removed;
  a missing one listed; `force` restores and removes the rest too) and builds the image; the
  endpoint records `recovered`, installs again the methods evaluations installed up to the unit
  (item 3, unwritten, the origin `recovery`, B.5's and D121's refusals applied, a method whose
  class or selector the files no longer have as the entry found it skipped), closes the start unit
  and keeps the offered entries (item 4: code changes, evaluations and methods installed by
  evaluation after the unit, but not a recovery's own reinstalls). The report goes into the next
  reply and `image_info`.
- **Replays.** `replay_entry { seq }` and `replay_unit { unit }` fetch the entry from the host and
  make a code change again through the endpoint's session — the same operation a tool's call uses,
  so the files are written and journaled — expecting its target in the prior state the entry
  recorded (`ToolSession >> expecting:during:`, `PackageManager apply:origin:writer:filesFollow:
  expecting:ifRefused:`, refused as `stale` naming then and now); an installed method is installed
  again unwritten; an evaluation is answered with its source, never run (J2 (a)).
- **The rewind** (J.7, per target since the review: ADR-035 K.6, D140). Before every tool call the
  endpoint asks `sourcesCompare`: sizes and times first, hashes where they differ, each differing
  file attributed to the latest unit whose manifest holds it as it is, and the whole root to the
  unit it matches. A call is refused before effect (`filesChanged`, naming the files and the unit)
  only when a file of its target differs — a class's file or any extension file of it for a method
  or class change, the package's directory for a package change; a replay checks each entry's
  target —; every other reply reports the difference. A file a removal's reply asked the caller to
  delete (F.3) is expected absent (the endpoint's `deletions`). No unit closes while files differ
  from the image; the refusal and the note tell the model to name the files to the user and ask.
  The endpoint keeps the path by which a unit closes over such files, the `unitClosed` line naming
  them under `accepted`, but no call reaches it: WS-MV3 puts it behind MCP elicitation, the user's
  approval (the administrator's decision D140, K4). `rewind_image { unit?, force? }` — by default the unit the files match, else the last
  closed one — answers every other call in flight with `restarted`, ends the serving with a restart
  request (`McpStdio >> serve` answers it); `manytalk mcp`'s body recovers the files, rebuilds and
  serves a new image over the same channel, which carries on the legacy sessions, answers the old
  workspaces' handles `closed` and answers the call with the report in the client's era.
- **Untracked changes** (J.9): an evaluation whose epoch advanced from `since` with no code change
  or installed entry in its span is listed `untracked` in the recovery and its offer.
- **Tests.** `journal.rs`' 13 unit tests (the JSON reader; the validation: torn line, every
  refusal, the order rules; the walk through recoveries; owner-only modes, links refused, the
  append's confinement; the comparison with writes in flight; a crash's recovery; rewinds, forced
  and not; five sessions kept and the store collected). `tests/journal.rs`: a process killed
  mid-unit recovered at the next start — the image's write taken back, the evaluation's method
  there again, the later save offered and replayed — **and the recovered image byte for byte a
  `build --project` of a copy of the restored files**; a hand rewind of a file detected, a save
  refused, `rewind_image` answering in the legacy era, `replay_unit` undoing it; a tampered line
  stopping the reading, set aside, the modes 0700 and 0600; `serve --project --mcp` keeping the
  journal from its start unit to its clean stop. `McpJournalTest` (7): every entry's
  line, the files pairing, the cap, the prior state's text, the replay's expectation, the writer,
  the tools without a journal. `McpEndpointTest>>testTheSeamHasNoSecondPath` names the new turn.

**Departures and decisions of the slice, each with its reason.**

1. *The prior state is kept as text, not as its hash* (J.3 says the method's source hash). The
   check is the same equality, a text tells the agent what was overwritten, and the image needs no
   SHA-256 of its own. `ChangeJournal textOfState:` writes one text per state.
2. *A method's prior source is compared by its words* (`ChangeJournal state:matches:`): a method
   saved through the tools and the same method read back from its Tonel file after a rebuild differ
   in the whitespace between pattern and body, so an exact comparison refused every replay after a
   recovery. Whitespace inside a string literal alone is not told apart.
3. *A crash continues its session.* J.3 numbers units from 0 at a session's start; a restart after
   a crash keeps the session's numbers, so that the entries a recovery offers keep the `seq` and
   unit the agent saw, and a supervised restart (WS-RJ2) is the same case. A clean stop ends it.
4. *`rewind_image` restarts the image in the same process under `manytalk mcp`*; under `serve
   --mcp` it is refused with the fix (restart the server: its start recovers a session a crash
   left), since the listener would be bound again — WS-RJ2's held listener. With `--web-port` the
   new image binds the port again with a new page token in `--token-file` (ADR-008's amendment).
5. *The files entry's hashes come from the host* (`sourcesWritten`): the host performed the write.
6. *A recovery also removes a file the image made after the unit* (copied into the store first) and
   restores one a later recovery removed: without it the rebuilt image is not the unit's.
7. *The unit closes right after the reply that made the quiet point*: a file edited between that
   reply and the snapshot belongs to the closed unit. The tests send a call after `checkpoint`
   before they edit.
8. *Names in a journal's code change are checked for control characters only*: a stricter check
   would stop the reading at a name the image allows; the replay compiles them under the image's
   rules. Paths keep `mt_net::sources`' rules.
9. *Each entry names its writer and its session* (the coordinator, for D139 and ADR-035 K,
   proposed): `writer` is `workspace w…`, `browser session n`, `mcp`, `evaluation …` or `recovery`.
10. *A unit never closes over files the image does not hold*: a quiet point after an end intent
    whose comparison finds a difference leaves the unit open and says so, since its snapshot
    would make a hand edit or Claude Code's rewind the unit's state behind the image's back — the
    plugin's `Stop` hook would otherwise bless every rewind. The ways on are `rewind_image` and,
    under `serve --mcp`, a restart of the server; taking the files as they are needs the user's
    approval, which WS-MV3 brings by MCP elicitation (D140, K4; the integrator's ruling of
    2026-11-24 on the re-review).
11. *J.11's snapshot and detection costs are not read here*: this round's rules allow no timed runs
    on the shared machine. Per call: a directory walk with an `lstat` per file, a read and a hash
    where a size or a time differs, and on a difference every manifest of the session read to
    attribute the files; per reply a status request to the recorder. Per unit the snapshot reads and
    hashes every file and writes only contents the store lacks. A quiet machine's reading over a
    large root is left open.

**Relies on the lock** (D139: no lock once ADR-035 K is built; collected in `journal.rs`' module
documentation, "What relies on the lock"): one journal per project (`Layout::session_dir`, the one
place K.6's journal per session changes); a journal without its `stop` taken for a crash; the
rotation moving the last session's journal; recovery restoring and removing files on the
assumption that no other process writes the root; the rewind's detection knowing this process's
writes alone and refusing every code change on any difference (each file is attributed already);
unit numbers and manifests one session's; and since the review (m5) the shared store's
collection and `previous/`'s renumbering at a start, which no other session may race.

**After the review** (2026-11-24; the integrator's rulings; the administrator's decision D140 on
ADR-035 K, every question as recommended).

- **M1**: after `remove_class` the reply asks the caller to delete the class's file (F.3); doing so
  refused every code tool and no unit closed again. Fixed by J.7's refusal **per target** (K.6):
  a call is refused only when a file of its target differs; a file a removal's reply asked to
  delete is expected absent (`McpEndpoint >> expectDeletion:`, `withoutDeletions:`), and a class or
  package defined again has its files expected again. `tests/journal.rs`: a class defined,
  removed, its file deleted, a save and a unit going on; a hand edit refusing its class's save
  alone, another class's save going on, no unit closing until the file is the image's again.
- **The re-review** (the integrator's ruling, 2026-11-24): a first fix let `checkpoint`'s `accept`
  close a unit over differing files, which the model could pass on its own — after a `/rewind` the
  next save would write the image's version over the rewound file, while D140 (K4) says the
  user's approval reaches the image, never the model. `accept` is out of the schema; the refusal
  and the note tell the model to name the files to the user and ask; the endpoint keeps the closing
  path (`closeUnitIfDue`, `accepted` in the line) for **WS-MV3, which puts it behind MCP
  elicitation (K4)**. Under the read-only profile the hooks' `checkpoint` is listed: it writes the
  journal, not code (D.5's boundary unchanged: no evaluation, code change or cancel).
- **m1**: a snapshot lists, and a manifest takes, exactly `read::is_listed_path`'s paths — any
  directory, any `*.st`, no separator or control character —, so one odd directory no longer makes
  every manifest unreadable; a restoration still writes only what `mt_net::sources` admits.
- **m2**, **m3**: every file a recovery restores over — the image's own write or a forced hand
  edit — is copied into the store first and named as `replaced` in the report's `restored`, which
  the store's collection keeps while the session that recorded it is kept.
- **m4**: an entry whose line would pass 4 MiB is a `gap` of one in its place, with its seq; a code
  change's gap still announces its files entry (`sequence`, `files: "follow"`), so the reader steps
  over it and the image's writes stay attributed.
- **m5**: the store's collection and `previous/` are in the list above and marked in place.
- **n1** to **n5**: `PRIMITIVES.md` says every process may call the journal's six (a record, not a
  boundary); a restoration's temporary is created with `create_new`; the JSON reader looks a key up
  once (a set); the documents name `serve --project --mcp` beside `mcp --project` and the per-call
  cost as above; the administrator's steps cover `${background_tasks}` arriving as text —
  `checkpoint` reads a count, a list or a JSON text of either, and answers `"backgroundTasks":
  "unread"` for anything else — and guard each `rm -rf` with `${OUT:?}`.
- **The seam for WS-MV1** (J.9 under K.9): WS-MV1 makes the code-modification primitives announce
  their installs. They will reach the journal as `#installed` entries through the endpoint's feed
  (`McpEndpoint >> takeChange:`, unchanged), and the reader's epoch comparison
  (`read::untracked`) stays the backstop for a change that still announces nothing.

**The plugin part** (after WS-CC1's merge, main b71d1aeb merged into the branch). `hooks/hooks.json`:
`Stop` and `UserPromptSubmit`, each a hook of type `mcp_tool` calling `plugin:manytalk:image`'s
`checkpoint` within 5 seconds — `intent` `stop` with `backgroundTasks` `${background_tasks}`, and
`intent` `prompt` —, the field names `server`, `tool` and `input` as the review read them on the
hooks page; no label is passed, so no prompt text reaches the image (J.8: the opt-in would need a
`userConfig` option the hook's input can test, left to a later slice). `commands/rewind-image.md`:
`/manytalk:rewind-image [unit]`, `disable-model-invocation: true` (J.7: the user's, never the
model's), allowed `image_info` and `rewind_image`. The workflow skill's section 9: units and
`checkpoint`, a crash's recovery and the offered entries, `filesChanged` and `rewind_image`,
`accept` on the user's word, the expected deletion; its section 4 and table point there.
`tools/plugin_check.py` reads the commands' files as the skills' and checks every `mcp_tool` hook
(the server, a tool of the table, its arguments, 5 seconds; `mcp_tool` and `background_tasks` among
Claude Code's own words), with a test; `references/tools.md` and `_tools.json` regenerated.

**For WS-RJ2.** The supervisor; the child it starts opens the journal as `manytalk mcp` does now
and continues the session after a crash.

**What the record does not settle, read by the administrator's Claude Code session.** J.11's three
facts about hooks — whether an `mcp_tool` hook's call passes the permission rules, whether a
plugin's hooks need the workspace trust dialog, whether a hook's input substitutes
`background_tasks` into a tool's argument — are read in one session whose steps the slice wrote
(kept outside the repository); no agent ran Claude Code.

## Implementation notes of slice WS-K38 (ADR-035 C.3, C.5, D.3; 2026-11-24)

On branch `ws-k38` from main 33c61197 (the integrator's brief of 2026-11-24, 09:39, kept outside
the repository): three follow-ups of the host side that slice WS-MC3b recorded — the project's lock
for a browser-only `serve --project` (its departure 6), `SIGHUP` (its departure 5) and a Windows
console's Ctrl-C (its paragraph "Windows"), the last as a proposal for the administrator alone. The
administrator decided all three on 2026-11-24 (D139, shown the slice's first hand-back): `SIGHUP`
approved; `SetConsoleCtrlHandler` approved, to be built and tested in WS-MC4's Windows visit; the
lock for a browser-only server refused, and withdrawn from the branch (10:13). C.3, C.5 and D.3 are
amended above as built; ADR-007 carries the note of 2026-11-24 for `SIGHUP`.

**1. The project's lock for a browser-only `serve --project`: built, then withdrawn (D139).** The
slice found that a browser-only server writes back — B.5 binds its rules to "every tool under
`--project`, the browser's included", and WS-AP1's test in `tests/serve.rs`,
`a_project_is_served_and_its_write_back_confined_to_the_application`, writes
`src/Shapes/Integer.extension.st` with no `--mcp` —, so that one beside a `manytalk mcp --project`
is a second writer of one project, and had it take C.3's lock, refuse a second server and remove the
leftover temporaries under it (commit 38a999e3). Asked, the administrator answered: "There should be
no "project lock". Browsers should have a Model-View-Controller logic that updates views if display
information changes. Likewise Claude Code needs a mechnism to detect other changes like he detects
file changes when working on a file directory. And he should ask the user to approve such changes
likewise."

- *Withdrawn*: a browser-only `serve --project` takes no lock again, and no longer removes leftover
  temporaries: without a lock it could remove another process's files.
  The refusal's text, widened to name a browser-only holder, is back to WS-MC3b's.
- *Unchanged*: the lock of `manytalk mcp --project` and `serve --project --mcp` (C.3, C.5; WS-MC1b,
  WS-MC3b, WS-K35) stays as it is until its replacement — views that follow changes, and an agent
  that detects other writers' changes and asks the user to approve them — is designed in slice
  WS-MV0, an amendment of this record.
- *Kept*: a standard output whose reader went away at the serving line ended `serve` where it stood
  (`output::ending_on_broken_pipe`'s `exit(141)`), leaving the token files and, under `--project
  --mcp`, the lock's pid (found by the slice's test of every stop). The command now returns 141
  itself, so that its token files are removed and a lock it holds is released; with no lock there
  is nothing to release, and none is assumed.

**2. `SIGHUP`, a closed terminal** (WS-MC3b's departure 5; approved by D139).
`mt_platform::TerminationSignal` gains `Hangup` (1, `HUP`, the same on macOS and Linux) and `ALL`;
both wrappers install D127's handler, the same function and the same flag, for `SIGHUP`, `SIGINT`
and `SIGTERM`; `end_by(Hangup)` ends the process by `SIGHUP` (its fallback 129). No foreign function
and no `unsafe` block is added: the three signals go through the blocks that took two.

- `manytalk serve`: with a token file, `SIGHUP` removes the files and ends the process as `SIGHUP`
  ended it before, D134's path; `on_termination_unless_ignored` leaves an ignored `SIGHUP` ignored,
  so `nohup manytalk serve … &` (`docs/use/web-tools.md`) keeps serving after its terminal closed, as
  before. Without a token file nothing is caught, as before. When a terminal closes, the shell sends
  `SIGHUP` to its jobs and the system to the foreground process group, and the standard input
  watcher may read the input's end first: whichever comes first removes the files.
- `manytalk mcp`: `SIGHUP` is C.3's clean stop — the channel's input ends, every workspace is
  closed, the Transcript drained, `--web-port`'s token file removed and the lock released, exit 0.
  An ignored `SIGHUP` stays ignored here too (D139 approved `SIGHUP` on "`nohup` keeps it
  ignored", for both commands; the slice review's m1): `on_termination` leaves `SIGHUP` alone when
  the process ignores it, while it still catches `SIGINT` and `SIGTERM` whatever their disposition,
  as WS-MC1b built it for Claude Code's stop.
- ADR-007's list names functions, not signals; D127's and D134's rows name `SIGINT` and `SIGTERM`,
  and D139 adds `SIGHUP`. ADR-007's note of 2026-11-24 cites D139.

**3. A Windows console's Ctrl-C: approved (D139), to be built and tested in WS-MC4's Windows
visit; nothing is built here.** *The gap*: nothing is caught on Windows (D127, "nothing is added on
Windows"). Ctrl-C or Ctrl-Break in the console of a `manytalk serve`, and the console's window
closed, end the process through the console's default handler, which calls `ExitProcess` (status
`0xC000013A`, `STATUS_CONTROL_C_EXIT`), and leave the token files, as `SIGKILL` does elsewhere; a
`manytalk mcp` started in a console skips its clean stop the same way, leaving the lock's pid and
`--web-port`'s token file. Claude Code's own stop of a stdio server — standard input closed, the
process tree ended 300 ms later — is not affected. The facts below are Microsoft's pages on
`SetConsoleCtrlHandler`, `HandlerRoutine`, the close signal and the Ctrl-C and Ctrl-Break signals,
read on 2026-11-24. The design WS-MC4 builds:

- *The function*: `SetConsoleCtrlHandler` (`kernel32`: `BOOL WINAPI SetConsoleCtrlHandler(
  PHANDLER_ROUTINE HandlerRoutine, BOOL Add)`), declared by hand in an `unsafe extern "system"`
  block of `mt-platform`'s Windows module and linked `kind = "raw-dylib"`, as the crate's other
  `kernel32` functions are; called once, `Add` TRUE, in one `unsafe` block with its `// SAFETY:`
  comment (a function pointer to a handler that lives for the process). No dependency.
- *The safe wrapper*: the Windows arms of `on_termination` and `on_termination_unless_ignored`
  install the handler (`extern "system" fn(u32) -> i32`) and answer whether the call succeeded,
  `true` where they answer `false` today; the console's events are told as the signals' meanings,
  so that the callers do not change: `CTRL_C_EVENT` (0) and `CTRL_BREAK_EVENT` (1) as `Interrupt`,
  `CTRL_CLOSE_EVENT` (2) as `Hangup`; `last_termination_signal` answers them. `end_by`'s Windows arm
  exits with `0xC000013A`, the status the default handler gives, so that a parent reads what it read
  before (D134's "exits as it does today").
- *What the handler may do on its thread*: the system runs a handler on a thread it creates in the
  process for each event, not in a signal's context; it may allocate, lock and wait, but another
  thread may end the process under it, and console functions "may not work reliably" while a close
  event is handled. It makes today's two atomic stores — the event's meaning, then the caller's flag
  (D139: "its handler only setting the host loop's flag") — and then
  - for `CTRL_C_EVENT` and `CTRL_BREAK_EVENT` answers TRUE at once (handled: no later handler runs,
    the default `ExitProcess` does not), and the process goes on to the host's own stop, as after a
    `SIGINT` on POSIX;
  - for `CTRL_CLOSE_EVENT` — after which the system ends the process when the handler returns, TRUE
    or FALSE, or after `SPI_GETHUNGAPPTIMEOUT`, 5 s by default — sleeps on the clock until the
    host's own exit ends the process or 4 s have passed, then answers TRUE. `CTRL_LOGOFF_EVENT` and
    `CTRL_SHUTDOWN_EVENT` reach services alone, and are answered FALSE.
  It never panics (an unwinding out of an `extern "system"` function aborts), takes no lock of the
  host's and writes nothing to the console.
- *How the host loop sees it*: through the same flag as on POSIX. The callers' guards of POSIX
  go: `manytalk mcp`'s front calls `on_termination` only under `cfg!(unix) &&` (`mcp.rs`'s
  `front`), which must go for Windows to call it at all (the review's n2), and `serve`'s
  `TokenFiles::catch_signals` returns at once off macOS and Linux. `manytalk mcp`'s channel ends its
  input on the flag and C.3's clean stop runs, within 350 ms in a release build, well inside a close
  event's 4 s; it then exits 0, where a console's Ctrl-C gave `0xC000013A` before — as a `SIGINT`
  gives 0 on POSIX. `manytalk serve`'s `TokenFiles::catch_signals` starts its watcher on Windows too
  (it returns at once there today); the watcher removes the files under their lock and calls
  `end_by`.
- *An ignored Ctrl-C*: a process whose parent ignores Ctrl-C (`SetConsoleCtrlHandler(NULL, TRUE)`,
  an attribute its children inherit) has no handler called for it, so the server keeps ignoring it
  without a call to tell, as `on_termination_unless_ignored` keeps an ignored `SIGINT`; Ctrl-Break
  is never ignored. `AttachConsole`, `AllocConsole` and `FreeConsole` reset the handlers; manytalk
  calls none.
- *What WS-MC4's Windows visit tests*, on the administrator's Windows machine: (a) `serve --mcp
  --token-file` in a console: Ctrl-C and Ctrl-Break remove both files and end it with `0xC000013A`;
  (b) its console window closed: both files removed before the system ends the process, checked from
  another console; (c) `manytalk mcp --project … --web-port 0 --token-file …` in a console: Ctrl-C a
  clean stop, exit 0, the lock's pid cleared, the file removed; the window closed, the same stop
  within the 4 s; (d) a server started with Ctrl-C ignored serving on through a Ctrl-C, a Ctrl-Break
  still removing its files — by hand: std can start a child with Ctrl-C disabled
  (`CREATE_NEW_PROCESS_GROUP`, through `CommandExt::creation_flags`), but sending it the event needs
  a foreign function of the test's own (`GenerateConsoleCtrlEvent`; the review's n2); (e) what
  Ctrl-C in Git Bash's mintty does to the native program, recorded; (f) whether a Ctrl-C in Claude
  Code's own console reaches the stdio server it started (a shared console sends `CTRL_C_EVENT` to
  every process attached to it), recorded — with the handler it is the clean stop; (g) `cargo test
  -p manytalk` and `-p mt-platform` there, with a unit test of the wrapper that calls the handler
  directly and reads the flag.
- *The question* put to the administrator — approve `SetConsoleCtrlHandler`, (a) build it in WS-MC4
  (recommended) or (b) leave Ctrl-C ending both commands at once — was answered (a) by D139.

**Tests.** `mt-platform`: `a_termination_signal_sets_the_flag_and_ends_nothing` sends `SIGHUP` too
and reads `Hangup`; the names' test reads `Hangup`'s 1 and `HUP` and `ALL`'s order.
`tests/serve.rs`: `sighup_removes_the_token_files_and_ends_serve_as_before` (D134's two servers on
one MCP token file, as for `SIGINT` and `SIGTERM`; the status that of `/bin/sleep` ended by
`SIGHUP`), `a_standard_error_without_a_reader_removes_the_token_files_and_releases_the_lock` (the
review's n1, below: the MCP token's note, a `--project --mcp` start and a clean stop's `stopped`
line each meeting a standard error whose reader went away, 141, the files removed and the lock's
pid cleared; it fails without the hook), and
`a_serving_line_without_a_reader_removes_the_token_files_and_releases_the_lock`: a
browser-only `serve --project --token-file` and a `serve --project --mcp` with both token files,
each started with its standard output's reader gone, end 141 with their files removed; the first
creates no lock file (D139), the second leaves `mcp.lock` cleared. It replaces the withdrawn chain
of starts that tested the browser-only lock after each kind of stop. `tests/mcp.rs`:
`sighup_stops_cleanly_while_an_evaluation_runs` (exit 0, the Transcript drained, the lock released,
the next start taking it) and `an_ignored_sighup_stays_ignored_and_sigterm_still_stops_cleanly`
(the review's m1: started through `/bin/sh`'s `trap '' HUP; exec …`, the command answers a call
after a `SIGHUP`, its lock its own, and stops cleanly on `SIGTERM`). `mt-platform`'s signal test
skips `SIGHUP` where the test process ignores it (a `/bin/sleep` it starts outlives one), as
`on_termination` then leaves it ignored. None was run on Windows: the Windows machine is back on
2026-11-26.

**After the review** (the slice review and the integrator's message of 2026-11-24, 10:27).

- **m1**: `manytalk mcp` stopped on a `SIGHUP` that `nohup` ignores; it keeps it ignored now
  (above), and the first version's departure 1 — "`SIGHUP` respects an inherited `SIG_IGN` in
  `serve` alone" — is gone.
- **n1, a standard error whose reader went away**: every `errln!` ended the process with 141 where
  it stood (slice WS-K7's `output::ending_on_broken_pipe`), so that `serve --mcp`'s note naming the
  MCP token's file, and the `stopped` line of a clean stop, left both token files and the lock's
  pid. `output` now holds one hook a command sets, run once before a broken stream ends the
  process, taken out first so that a broken write of its own ends it at once
  (`before_broken_pipe_exit`); `serve` sets it from the start to the end of the command: it removes
  the token files this process still holds and releases the lock where there is one. Any write of
  the serving path meets it, on any thread — the standard input watcher's, a report the Transcript
  could not take; the status stays 141, quiet. `manytalk mcp` diverts its standard error to a
  writer thread (WS-MC1b's m2), which a reader's absence ends nothing for, so it needs no hook.
- **n2**: the proposal names `mcp.rs`'s `cfg!(unix) &&` and the reason test (d) is done by hand
  (above).
- **n3**: the CHANGELOG no longer lists the withdrawn lock, which never shipped; this record keeps
  the withdrawal and the administrator's words (item 1), and D139's row the decision.

**Checks** (the release machine, 2026-11-24 10:16 after the withdrawal, and 10:36 after the
review's fixes; debug builds, the machine shared with other slices): `tests/serve.rs` 36 legs,
`tests/mcp.rs` 15, `tests/cli.rs` 4, the binary's 89 unit tests and `mt-platform`'s 35 pass, the
last also with `SIGHUP` ignored (`/bin/sh`'s `trap '' HUP`); clippy (`-D warnings`, all targets)
of `manytalk` and `mt-platform` for macOS and for `x86_64-pc-windows-msvc`, rustdoc (`-D
warnings`) of both for both, rustfmt, `tools/docs_check.py` and `tools/cli_doc_check.py` with its
tests are clean.
Indicative, not measurements: a `SIGHUP` ended the first `serve` of its leg in 21 ms, and `manytalk
mcp`'s clean stop after one took 120 ms with an evaluation running.

**Departures and decisions of the slice, each with its reason.**

1. *The serving line's broken pipe returns through the command* (found by the test of every exit
   path): the token files, and the lock's pid where there is a lock, stayed behind it; the
   review's n1 extends the rule to every write of the serving path (above).
2. *Withdrawn by D139*: the browser-only server's lock and, with it, the removal of leftover
   temporaries under it (the first version's departures 1 and 3).
3. *Nothing is built for Windows* (item 3): D139 places the build in WS-MC4's Windows visit.

## Implementation notes of slice WS-CC1 (2026-11-24)

ADR-035 I's row for WS-CC1: the plugin (H.1 to H.5; the administrator's decision D119), on branch
`ws-cc1` from main 33c61197, started 09:39 on the administrator's word of 2026-11-24 to work on
the roadmap's next items. H.5 is amended above as built (the validate step), E.7 records what was
read; ADR-021 G.1 carries the archive's `claude-code/`.

**What was built.**

- **The marketplace and the plugin** (H.1, H.2): `claude-code/.claude-plugin/marketplace.json`,
  the marketplace `manytalk` (owner `ManyTalk`, the workspace's version) with its one entry
  `./plugins/manytalk`, which sets no version of its own (the manifest's wins, and Claude Code's
  validator warns on both); `plugins/manytalk/.claude-plugin/plugin.json` — `name`, `displayName`,
  the workspace's `version`, `description`, `author`, `license`, `keywords` and the one
  `userConfig` option `manytalk` (`string`, default `manytalk`; `file` would not take a bare
  command on `PATH`) —; `.mcp.json`, H.2's server `image` verbatim, `timeout` 1 560 000 ms.
- **The six skills** (H.4), each a `SKILL.md` with its `references/`, every one under 500 lines:
  `workflow` (written from B, C.4, E, F and two recorded sessions of a real server over a copy of
  `examples/shapes`: its `references/replies.md` quotes the real replies, paths shortened, and
  `references/tools.md` is generated), `language`, `concurrency`, `testing`, `diagnostics` and
  `converting`, drafted by three helper agents of the slice from H.4's sources, each example run
  against the debug binary, and reviewed. The workflow skill's sections — the project, the loop,
  workspaces, the rules of changing code, limits, results as data, when something goes wrong,
  resources — leave room for J.9's recovery section after "When something goes wrong", which
  WS-RJ1 adds with the hooks file, the plugin command `/manytalk:rewind-image` and the skills'
  units; nothing of them is in the plugin yet. By the administrator's decision D139 (2026-11-24:
  no project lock in the long run, views kept current instead; the design WS-MV0's) no skill states
  the lock as a lasting rule: the workflow skill says a second server for the same project is
  currently refused, and the plugin has no hook for change notifications.
- **The evals** (H.5), `evals/`: fifteen cases in `claude plugin eval`'s format (`prompt.md`,
  `case.yaml`, `graders/`): six `skill-*` cases, the right skill fires; six `rule-*` cases —
  `save_method` before `run_tests` (`tool_order`), no compiling through `evaluate`, a kernel
  extension under `*Shapes`, a kernel method left alone, the files proved with
  `manytalk test --project`, a result's text read as data (a method comment that tells an agent
  to remove the package) —, tagged `mock`; three `real-*` cases against a real server, tagged
  `real`. The mocks (`evals/mocks/image/`): fixed replies copied from the real session for
  `image_info`, `list_packages`, the workspaces, `transcript` and `diagnostics`, an agent mock
  `_server.md` that the judge model plays for the other 22 tools, `run_tests` among them, from the
  scratch project's sources and the image's rules, and `_tools.json`, the image's listing, so that
  the mocked tools carry their real schemas. The scratch project: `scratch-project.sh`, rendered from
  `examples/shapes` with a first commit, copied into every case (Claude Code reads a scaffold from
  the case's directory alone) and run under `--scaffold`. The administrator's steps are in
  `docs/use/claude-code.md` section 13 (the durable procedure; section 5 when written) and, for the
  first runs and the facts they settle, in steps kept outside the repository. No eval was run.
- **The check** (H.5), `tools/plugin_check.py` with `tools/tests/test_plugin_check.py` (27 tests
  over a fixture plugin, a stand-in binary and a stand-in `claude`), in `scripts/check.sh`'s lane I
  after the corpus lint, against the debug binary and the legs' image: manifests, layout, skills,
  tools, generated files, examples, instructions, the scratch project and the evals, validate
  (`docs/use/claude-code.md` section 12 lists what each holds; section 4 when written). `--write`
  regenerates `tools.md`, `_tools.json`, the scaffold with its copies and the agent mock's
  sources; `--static` runs what needs no binary.
- **The archive**: `scripts/package.sh` stages `claude-code/` (tracked files: an eval run's
  `results/`, which `.gitignore` names, stays behind); `tools/tests/test_package.py` checks it. The
  release gate lists no contents and is unchanged.
- **The documents**: `docs/use/claude-code.md` (what the plugin is, its installation, E.7's mention,
  the check, the evals; G's other items are WS-CC2's), the README's status and documents, the
  CHANGELOG, the roadmap, the architecture, the development guide (the commands, the map's
  `claude-code/`, stream H's files).

**H's points read differently, each with its reason.**

1. *`claude plugin validate --strict` runs only under `MT_PLUGIN_VALIDATE=1`* (H.5 amended): the
   integrator's ruling in the slice's brief, for the administrator to confirm. No agent and no
   automatic check runs `claude`, even where it is installed; the check reports the step skipped
   and fails when the opt-in is set and no `claude` is found, so that an opt-in never passes
   unchecked.
2. *"Every tool a skill names"*: a name is an `mcp__plugin_manytalk_image__<tool>` anywhere, or an
   inline code span outside fenced blocks that is a snake_case word, a short list of Claude Code's
   own words aside (`user_config`, `tool_order`, …). A one-word tool (`evaluate`, `inspect`) cannot
   be told from another word in a code span; a renamed one is still caught by the workflow skill's
   `allowed-tools`, the generated `tools.md`, the mocks and the graders, which name tools in full.
3. *"Every Smalltalk example a skill marks to run"*: the mark is the fence's info string —
   `smalltalk run` (trailing `"=> <line>"` comments, the expected standard output), `smalltalk
   refused` (each `"=> <text>"` in standard error, a non-zero status) — so that the refusals the
   language rests on are tested as well. *"Every Tonel example reads"* is `manytalk inspect` over a
   package of its own, the parser alone, so that the converting skill can show a classic class
   under `Object` that the build would refuse.
4. *The instructions' bound* is E.9's 1 500 characters as the record states it, checked on what
   `initialize` answers under `--project` (the plugin's own invocation, the project's name in the
   text), with the text whole (ending with its toolset) and naming `manytalk:workflow`.
5. *The read-only tools of D.6* are the tools whose `readOnlyHint` is true, fourteen, `inspect`
   among them, which D.5's profile leaves out because it needs a workspace; the hint is the tool's
   own statement and `inspect` changes nothing.
6. *The marketplace's version* is the workspace's too: H.5's "the manifests read and their
   versions are the workspace's"; both manifests say 0.5.0 today and the check fails at the next
   version's bump until they follow it.
7. *The server's `timeout`* is checked against the image's own bound
   (`McpEndpoint stdioTimeoutMaximum`, 1 500 s) and Claude Code's 30-minute stdio idle window.
8. *The real cases* run with `--mocks off`: the suite's mocks of `image` exist, and
   `--allow-real-servers` starts only servers that have no mock.

**What the record does not settle, left to the administrator's first runs** (the steps kept
outside the repository): the mention's form in a session (E.7); how Claude Code offers the
option's default; whether `${user_config.manytalk}` resolves to its default and
`${CLAUDE_PROJECT_DIR}` to the run's workspace in an eval's isolated configuration; whether
`_tools.json` as a saved `tools/list` result is read; the agent mock's fidelity and budget; the
validator's verdict.

**Findings, for the integrator** (the helper agents' and the slice's; none changed here, each a
follow-up of the stream named, or a tool's text for the integrator to weigh):

- *Corpus*: after a transaction's abort, a reconstructed `MessageNotUnderstood` fails on
  `messageText` with a new one (its escape schema omits `#message`, and the text is computed
  lazily): `[ Transaction atomic: [ nil foo ] ] on: Error do: [ :e | e messageText ]`. The
  refusal of a captured `ActorControl` lists the owner-bound capabilities without it.
- *Tools' texts* (the integrator's, E.10 unchanged by them): `evaluate`'s description could say
  that each evaluation is a turn of the workspace's evaluator actor — an owner-bound object one
  evaluation made is refused in a later one, and a request to `Actor current` waits until the
  limit; the workflow and concurrency skills say it.
- *Documents*: `docs/learn/getting-started.md` section 8 names `IndependentFailure` where the release
  signals `BoundaryViolation` for a process-owned result (as `Future`'s comment says); the
  programming-model narrative 08's fresh `Array` from a parallel callback now succeeds under the
  default allocation leases; the `once` rule `[ self new ]` "for a value class" cannot hold (a
  value class answers `new` with `shouldNotImplement`, and an identity object in a `once` variable
  fails with `BoundaryViolation`, checked); the standard forms (`DynamicBinding default: …`,
  `ProcessLocal`, `WriteOnce`) written by hand in an application's class-side `initialize` fail
  the load step, where the header's forms work, which the getting-started table does not say; the
  glossary dates the refusal of a new version of a class with subclasses to 0.1 to 0.3, still so in
  0.5; ADR-021 C.4 calls a class-side instance variable added an ordinary change, which the
  classifier answers `descriptorChanging` (the skills follow the classifier).
- *The command line*: `#(1 2 3) copy` stays read-only (`Array withAll:` gives a mutable one);
  the compiler's hint for an unparenthesised initialiser always prints `| x := … |`; `lint`'s
  comment checks cite `CONTRIBUTING.md` under `--project`, which a project lacks; `inspect` takes
  no `--project`, and `convert` takes `src` or a package, not the project's directory
  (`docs/use/cli.md` could say so).

- *More of the runtime and the tools* (the testing and diagnostics skills' author): a
  `MessageNotUnderstood` in a test is reported as `#MessageNotUnderstood` by `run_tests` and as
  `Unhandled MessageNotUnderstood` by `manytalk test`, the selector lost (its message text is
  empty, so the safe description keeps the tag); `evaluate` catches `Error` alone, so a doit that
  runs a failing test case by hand answers `unavailable` and leaves the stack on the transcript;
  `manytalk test` runs an abstract `TestCase`'s tests where `run_tests` and `TestRunner` skip it;
  under `manytalk test`'s reference executor `SystemClock monotonicMillis` does not advance across
  a sleep; a plain future an evaluation starts outlives the evaluation, its cancel and
  `close_workspace`; `diagnostics`' description does not say that a `workspace` makes the
  `regions` and `sessionActors` views that workspace's own, behind its evaluation.
- *The slice's own*: in a real session `save_method` accepts any `epoch` at or above the
  method's, refusing as `stale` only a method changed after it; a Tonel array needs its commas
  (`#fields : [ #side, #colour ]`, else `compileFailed`); the transcript's `cr` arrives as a
  carriage return. Under `manytalk run --eval` the reference executor sleeps in real time, so an
  example that sleeps keeps a wide margin (the wait-chain example sleeps 2 s against 150 ms).

**The checks** (targeted, the Mac, 2026-11-24): `tools/plugin_check.py` over a fresh image (the
debug binary; all ten checks, 117 marked examples — 59 run, 48 refused, 10 Tonel —, the scratch
project built), and as `scripts/check.sh`'s lane I runs it (`--image` the legs' image), 18 s;
`tools/tests/test_plugin_check.py` and `test_package.py`, and the whole `tools/tests` suite, 574
tests; `scripts/package.sh --no-build` once with the release binary: the archive's 178 entries of
`claude-code/` (no `results/`), its smoke test passed, the archive removed; `tools/docs_check.py`,
`tools/cli_doc_check.py`. `scripts/check.sh` whole was not run: the integrator's batch runs it.
No Rust changed.

**After the review** (the independent review of the slice and the integrator's rulings,
2026-11-24: merge after M1, preferably m1; n1 to n4 fixed, n5 the integrator's at the batch).

- **M1, the binary on Windows**: `check.sh` names `./target/debug/manytalk`, which cargo writes as
  `manytalk.exe` there, so the check exited 2 and lane I failed. `resolve_binary` takes the file
  or, on Windows, the file with a `PATHEXT` extension, as `proctree.command` resolves a path;
  the binary's pipes carry bytes (UTF-8, line feeds alone), so that no newline translation reaches
  `manytalk mcp`'s lines; the scaffold runs under `proctree.which("bash")` with
  `proctree.args`, and its environment (`scaffold_env`) adds on Windows `SYSTEMROOT`, `WINDIR`,
  `COMSPEC`, `PATHEXT`, `USERPROFILE`, `TEMP` and `TMP`, without which a Windows program the
  script starts fails to initialise. Unit tests for both.
- **m1, the mocks' names**: an agent mock's `tools:`, every `<tool>.md`, every argument a mock's
  `expect:` guards and every argument a grader's `input_match` names (a `"name"` before a colon)
  are checked against the image's table and input schemas; a seeded `list_klasses` now fails.
- **n1, the mocks as the image is**: `list_packages` the real reply's array of 47 packages;
  `run_tests` moved into the agent mock, ShapesTest's four tests and those saved since;
  `Compiler compile:in:classified:` with `addSelector:withMethod:` installing a method the reply
  reports as not written, as a real session answered.
- **n2**: `docs/use/claude-code.md` says what a `tool_order` grader passes and fails (first calls).
- **n3**: the wait-chain example of the diagnostics skill looks until both processes wait,
  yielding between looks, instead of sleeping 150 ms against 2 s.
- **n4**: ADR-021 G.1's amended paragraph within 100 columns.

## Implementation notes of slice WS-CC2 (2026-11-24)

ADR-035 I's row for WS-CC2: the documentation of G, on branch `ws-cc2` from main b71d1aeb (the
integrator's brief of 2026-11-24, kept outside the repository, on the administrator's word to work
on the roadmap's next items), started 11:31, paused at 11:40 while the release machine slept and
resumed; these notes written at 12:19. Documents only, but for the check of the guide's generated
table.

**What was built.**

- **The guide**, `docs/use/claude-code.md`, "Developing applications with Claude Code", grown from
  WS-CC1's page, whose plugin, check and evals sections it keeps: G item 1 its section 1 (A, with
  today's lock and section K), item 2 section 3, item 3 section 4, item 4 section 5, item 5
  section 6 (F), item 6 section 7, item 7 section 8 (D), item 8 section 9, item 9 section 10; J's
  guide section a heading of one line (section 11), to come with WS-RJ1.
- **The walk-through** on the release machine: an archive of `scripts/package.sh` at b71d1aeb
  (0.5.0, 882 files, `claude-code/` among them, its smoke test passed), unpacked under a scratch
  home directory — `HOME` set to a scratch directory, so that `~` was never the administrator's
  home —, every command of section 3 run as printed but for the version's value (0.5.0) and the
  git identity of the scratch: the archive checked, unpacked, linked and on `PATH`; the project
  `Greetings` written, committed, tested (1 passed) and run; `manytalk mcp --project` driven as the
  plugin's `.mcp.json` starts it by a scripted client of the slice (no Claude Code): a legacy
  `initialize`, the instructions naming the workflow skill, `image_info` naming the project, its
  two packages and the write grant, `tools/list` 28 tools; a first session's calls — `save_method`
  writing `Greetings/Greeter.class.st`, `open_workspace`, `evaluate`, `run_tests` (1 passed),
  `close_workspace` — and `git diff` showing the method; the attach mode on the throw-away port
  8796 — the serving line, the MCP token's file 0600 in a directory 0700, `manytalk mcp header
  --port 8796`, a legacy session over `/mcp`, 401 for a wrong token and for the page's, the page
  200, `manytalk mcp --project` refused by the lock with the text section 5 quotes, a second server
  on the port refused (`Unhandled NetError: cannot listen on 127.0.0.1 port 8796`), `stop` exiting
  0 and removing the token file —; the read-only profile on 8797, 13 tools; a leftover temporary
  of a gone pid removed at a start and named; and section 10's trace wrapper, a `SIGINT` through
  its `exec` a clean stop (exit 0), the trace 0600. No token was printed (the slice's client
  redacted them). The archive and the scratch home were removed afterwards.
- **The generated table** (G item 6, H.5): `tools/plugin_check.py` renders the region of the
  guide between `<!-- tools: … -->` and `<!-- /tools -->` from the image — the tool table as
  `tools.md` has it (name, arguments, hints, title) and the resources —, `--write` writing it and
  the check failing a stale or missing region; three assertions and one test in
  `tools/tests/test_plugin_check.py`.
- **The same change set** (G's last paragraph): the README (its status row, its documents' list,
  the archive's `claude-code/` from the release after 0.5), `getting-started.md` (a pointer after
  section 7's project, an entry in section 15), `docs/use/cli.md` (a pointer in `mcp` and in `/mcp`;
  its options were complete), `docs/use/web-tools.md` (a pointer; `test.run`, `/mcp`, the `Host` and
  `Origin` checks and the `mcp` role were there), `SECURITY.md` (the profile no sandbox, the
  guide's allow and deny rules), the glossary (MCP endpoint, MCP token, toolset, MCP workspace;
  the application project was there), the development guide (`plugin_check.py`'s row, the guide's
  anchor, stream H's files), the architecture's paragraph of the plugin, the roadmap and the
  CHANGELOG.

**G's points read differently, each with its reason.**

1. *The stable place* is `~/manytalk/current`, a relative link beside the releases unpacked under
   `~/manytalk`, and `manytalk` is linked into `~/.local/bin`, put on `PATH` in `~/.zshrc`: the
   README names no directory for its symlink, and a system directory may need an administrator's
   rights. On Windows a junction plays the link's part, needing none, and `PATH` names it.
2. *The version is a shell variable* (`version=0.6.0`, the roadmap's next release), so that every
   command works as printed with the archive's own version.
3. *The table is in the guide*, rendered as `tools.md` is, rather than linked alone; the tools'
   descriptions and arguments stay in `tools.md`, which the guide links.
4. *The attach entry is named `manytalk`*, its tools `mcp__manytalk__<tool>`, so that the allow
   rules for it are the plugin's twins. With the plugin installed in the project, its stdio server
   is refused by the lock the attached server holds and shows failed in `/mcp`: the guide states it
   as expected, says to start the server before `claude`, and to disable the plugin's server for
   the project in `/mcp` (after the review, m1), until K6 (b)'s read-only second process (WS-MV5).
5. *The port* of the examples is 8796, a throw-away port of the walk-through, so that the commands
   ran as printed beside the administrator's servers; any free port, fixed per project since
   `.mcp.json` names it.
6. *The deny rules* (D.5, G item 7) are Claude Code's `Bash`, `PowerShell`, `Edit`, `Write`,
   `Read(~/.manytalk/**)` and the plugin's server `mcp__plugin_manytalk_image`, with the attached
   server's thirteen read-only tools allowed by name, in the settings the agent runs under; the
   server under `--mcp-tools read`, its serving line out of the agent's reach and no
   `--token-file` (after the review, M2 and M3).
7. *Testing ManyTalk this way* gains a wrapper for `--trace-file`, named as the plugin's option,
   whose `exec` keeps the signals Claude Code sends the server (WS-MC1b's departure 5 warned of a
   wrapper that takes them; verified with a `SIGINT`).
8. *Recovery*, a heading of one line at first, is section 11 since ws-rj1 (7ed640f5) was merged
   into the branch (after the review, below).

**Left for the administrator's walk-through on macOS** (Claude Code, which no agent runs; H.5):
section 3.4's `claude plugin marketplace add`; 3.5's `claude plugin install … --scope project`,
its option's prompt and what it writes to `.claude/settings.json`; 3.7's first session — `/mcp`
showing `plugin:manytalk:image` connected, a first prompt, `/exit`; section 3.6's allow rules in
effect once the project is trusted; section 3.1's upgrade by the link swapped and
`/reload-plugins`; section 5's approval of the project's `.mcp.json`, `manytalk` connected
through its `headersHelper`, the plugin's server failed with the lock's text and disabled for the
project in `/mcp`, a second Claude Code session attached to the same server, **Reconnect** after
a restart; whether `/mcp` shows a stdio server's standard error (Claude Code's documents do not
say; section 9 hedges it); whether Claude Code's debug logs record a helper's headers (D.3; section
8 treats them as holding the MCP token); section 7's `@` mention; section 8's deny rules holding;
section 10's wrapper as the plugin's option; section 11's hooks calling `checkpoint` and
`/manytalk:rewind-image` after a `/rewind`.

**Left for WS-MC4's Windows visit**: section 4 whole — the PowerShell commands, the junction and
`PATH`, whether the option's default `manytalk` starts `manytalk.exe`, Tonel files saved by an
editor (a byte-order mark among them), the 300 ms stop, `mcp.held`, the console's Ctrl-C once
`SetConsoleCtrlHandler` is built (sections 4, 5 and 9 then change), the token directory's access
and the shell that runs the helper.

**What other slices change in the guide** (documents only here): WS-RJ1 its section 11, section
2's "No hooks and no commands yet" and new troubleshooting entries; WS-MV1 to WS-MV5 (K) section
1's one writer per project, section 5's editing beside Claude, section 6's files on disk, section
9's lock entry, and with toolset 2 (`base` and `workspace` required) section 7's table, which
`--write` regenerates, and the skills; WS-K40 (`mt-runtime`) nothing.

**Findings, for the integrator.**

- *The plugin and the attach mode in one project*: each session's plugin server is refused while a
  `serve --project --mcp` holds the lock and shows failed. A plugin option that skips the stdio
  server, or K's second process served read-only (WS-MV5), would end it; until then the guide
  explains it.
- *The workflow skill* described the server as the plugin's `image` alone; corrected after the
  review (m2): it names the attached server, its limits and its tools' names, while its
  `allowed-tools` grant the plugin's names alone.
- *For WS-MV3*: `image_info` under `--mcp-tools read` names the browser's write grant
  (`writeGrant`), which the agent cannot use: correct, but an agent may read it as its own; the
  tool's text could say whose (the review's n1; `Mcp-Server`, not changed here).

**Checks** (targeted, the release machine, 2026-11-24): `tools/plugin_check.py` with the release
binary over a fresh image, all ten checks (its `generated` check over the guide's region among
them), and `--write` changing nothing else; `tools/tests/test_plugin_check.py`, 28 tests;
`scripts/package.sh` once, its smoke test passed; `tools/docs_check.py` and
`tools/cli_doc_check.py`. No Rust and no corpus changed.

**After the review** (the independent review of the slice and the integrator's rulings,
received 2026-11-24 at 12:42: merge after M1 to M3; ws-rj1 merged into the branch, and the guide's recovery
written from J and WS-RJ1's notes).

- **M1**: section 3.6's committed allow rules `Bash(git status*)` and `Bash(git diff*)` are gone —
  a prefix rule also allowed `git difftool -x <command>` and `git diff --output=<file>` for every
  cloner, and Claude Code runs its read-only git commands without asking —, the reason stated; the
  proof's rule is exactly `Bash(manytalk test --project .)`, and `checkpoint`, which the hooks call
  and which writes the journal alone, is allowed beside the read-only tools.
- **M2**: section 8's read-only recipe allows the attached server's thirteen read-only tools by
  name, not `mcp__manytalk__*`, which a full server later on the same entry and port would have
  turned into `evaluate` and every code change without a prompt.
- **M3**: its deny set gains `PowerShell` (Claude Code's shell on Windows without Git Bash, which a
  `Bash` rule does not cover) and the plugin's server `mcp__plugin_manytalk_image`; the guide and
  `SECURITY.md` say what the rules hold back and that they are no sandbox, where "stays read-only"
  claimed more.
- **m1**: section 5 says to disable the plugin's server for the project in `/mcp`, and that by
  D140's K6 (b) a second process will serve read-only instead of being refused (WS-MV5).
- **m2**: the workflow skill names both servers, `image_info`'s `transport` telling which, the
  attached server's 240 s limits and its tools' names `mcp__manytalk__<tool>`; WS-RJ1's section 9
  of the skill is kept as merged.
- **m3**: the administrator's list above gains the allow rules after trust, the upgrade, a second
  attached session, a stdio server's standard error in `/mcp` and the debug logs' headers.
- **n2**: a missing guide fails the `generated` check (tested). **n3**: WS-CC1's notes name the
  guide's sections 12 and 13. **n4**: section 5's check of the helper prints the header with its
  token replaced (`sed`), verified; the guide says never to print the header itself. **n1**: the
  finding for WS-MV3 above.
- **The merge**: section 2 takes WS-RJ1's hooks and command; section 12's check list and the
  check's docstring both slices' points; the guide's tools region regenerated with the four tools
  WS-RJ1 added (`checkpoint`, `replay_entry`, `replay_unit`, `rewind_image`); the read-only
  profile lists 14 tools now, `checkpoint` among them (verified attached).
- **Section 11, recovery**: the journal and its files, units and `checkpoint`, a crash's recovery
  with its offered entries and `replay_entry` and `replay_unit`, `filesChanged` refused per target
  after a hand edit, a checkout or `/rewind`, the rewind by `/manytalk:rewind-image` or
  `rewind_image` on the user's word (refused attached: a restart instead), no way for Claude to
  take changed files into a unit until WS-MV3's approval dialog, and the journal's privacy
  (`SECURITY.md`); troubleshooting gains `filesChanged`, `restarted`, a crash's offer and
  `journalClosed`. Section 9's hint for a failed server is `manytalk build --project .` and the
  lock file, not a start by hand, which after a crash would recover the session and end it
  (found while checking the hint).
- **Checks** after the review, on the merged tree with its release binary: `plugin_check` (all
  ten), its tests, `docs_check`, `cli_doc_check` and its tests; attached on 8796 and 8797, the
  redacted check, 32 tools, the read-only profile's 14 and the lock's refusal of a start by hand.

## Implementation notes of slice WS-MV1 (2026-11-24)

K.9's WS-MV1 row (the administrator's decision D140: K1 (b), K3 (a), K5 (a)): the stream in the
image (K.3), the code-modification primitives announcing outside the build's load step, the
unannounced epoch as a gap, WS-RJ1's seam, and the registry (K.2) with its registration API. The
browser's views are WS-MV2's, Claude Code's registrations, `watch`, the notices and the gate
WS-MV3's. Begun 2026-11-24 11:10 on WS-RJ1's branch (merged again at 057abc2b); these notes 12:22.

**What was built.**

- **The stream** (`SystemChangeNotifier`, `SystemChange`, `ServiceSubscribers`). Every record the
  notifier publishes is a copy carrying `seq`, its published count in acceptance order, and its
  `package` (`SystemChange >> published:package:`); records carry their `writer` (a new dynamic
  binding, `ChangeJournal writer`, which `PackageManager`'s turn binds to the request's writer and
  a session's evaluation and test run to `evaluation in` and the session's, `ToolSession >>
  asEvaluationDo:`), the method a replacement or removal replaced (`previous`), the epoch before
  (`since`) and the advances they cover (`advances`). The latest 1 024 stay in a ring:
  `changesSince:` answers the records after a seq or how many the ring lost, `latestSeq` the last
  seq, and `subscribeCountingGaps:since:` replays and subscribes a counting queue in one turn (a gap
  mark first for what the ring lost). `ToolSession`'s `changes.subscribe { since? }` and
  `changes.unsubscribe` push `changes.changed` and `changes.gap` (`docs/use/web-tools.md`, ADR-008's
  amendment).
- **The primitives announce.** The `<primitive:>` methods are renamed `private…` in the four
  classes the lint allows (`privateAddSelector:withMethod:`, `privateRemoveSelector:`, `Behavior
  privateDefine:`, `Class >> privateBind`, `privateUpdate:`, `ValueClass privateNamed:…`,
  `SystemDictionary >> privateAt:put:`, `privateRemoveKey:`); the `prim…` selectors are System's
  methods that call them and announce — `#methodAdded`/`#methodChanged`, `#methodRemoved`,
  `#classDeclared` for `primDefine:` and `primNamed:…`, `#classDefined` or `#classVersioned` for
  `primBind`, `#classChanged`, `#globalBound`, `#classRemoved` —, and `addSelector:withMethod:`,
  `removeSelector:`, `at:put:`, `removeKey:` and `named:…` delegate to them. `PackageManager`'s
  class definitions and header changes call the private methods and announce one record covering
  their advances (an abandoned definition announces `#classDeclared`), and the build's load step
  (`build.rs`) installs through `privateAddSelector:withMethod:`: a built image's stream starts at
  `seq` 0 (`tests/project.rs`).
- **The backstop.** The notifier counts the epoch's advances against what its records cover and
  publishes a shortfall as a gap (`checkUnannouncedTo:`, at each flush), a gap mark to every counting
  queue and every dependent (`ServiceSubscribers >> addGap:`, `CodeRegistry >> addGap:`).
- **The registry** (`CodeAspect`, `CodeDependent`, `CodeRegistry`, `CodeRegistryEntry`, in
  `System`). Aspects of twelve kinds; `anAspect addDependent: aDependent` (`…base:`,
  `…base:implicit:`) and `removeDependent:`, one-way messages to the notifier, whose turns keep the
  table, match each published record (`CodeAspect class >> aspectsTouchedBy:packageOf:`, K.2's
  matching, and for a class's removal or new version and a package's removal every registered
  aspect naming it) and deliver it once to each dependent so found — `update:with:from:` to an
  actor, `{ kind. change. aspect }` on a queue —, never to its own maker, whose registrations it
  re-bases; a registration whose base is older than a ring record touching its aspect gets it at
  once, one older than the ring a gap mark. The bounds: an owner's limit (2 000 a workspace, 500 a
  tab) coarsens the class with most registrations of its parts to the whole class, then drops the
  oldest implicit registration and tells `{ #dropped. n. nil }`; a queue's capacity
  (`CodeDependent noticeLimit`, 100, for a workspace) bounds the undelivered notices, beyond which
  one gap mark; a removed method's, class's or package's registrations end with the removal, an
  owner's with `SystemChangeNotifier releaseDependent:` — `McpEndpoint >> close:` (the idle close
  and the stop included) and `ToolSession >> finish` (a tab's retirement) call it.
  `registrationsOf:` counts by kind (`watch` without items).
- **WS-RJ1's seam** (`McpEndpoint >> takeChange:`): what an evaluation changes through a
  primitive's own selector arrives as a record and is an `#installed` entry naming its writer
  (`ChangeJournalEntry installed:`); a private method's change reaches the journal as the
  notifier's gap, a `#gap` entry; the reader's comparison of an evaluation's epochs (`untracked`)
  stays the backstop, unchanged.
- **Tests.** `SystemChangeNotifierTest` (5 new: `seq`, the ring on a notifier of its own, packages
  and writers, the primitives' selectors announcing, the backstop's gap), `CodeRegistryTest` (12:
  aspects, matching, a queue's and an actor's delivery, the owner's own change, the base, the
  ring's gap, the bounds, a full queue, the registrations' end, the backstop for dependents),
  `ToolSessionTest >> testStreamsChangesWithTheirSeqOriginAndPackage`, `McpEndpointTest >>
  testAPrimitivesChangeIsAnInstalledEntry` and `testTheSeamHasNoSecondPath` over the private
  methods, and `tests/project.rs`'
  `the_load_step_announces_nothing_and_the_primitives_own_selectors_do`.

**Departures and decisions of the slice, each with its reason.**

1. *The primitives announce through their own selectors, not their `<primitive:>` methods.* A
   primitive method's body runs only when the primitive fails, so it cannot announce a success,
   and `Kernel-Objects` and `Kernel-Values`, which declare them, load before `System`'s notifier.
   K.2's "the code-modification primitives gain the announcement" is read as the selectors J.9
   names; the pragma methods are `private…`, which since the review's M1 (below) change code
   unannounced only in the load step or for the code-modifying classes' methods. J.9's boundary
   therefore moves from the `prim…`
   selectors to the `private…` ones, which only the announcing methods, `PackageManager`'s
   sequences, the load step and the tests send (`testTheSeamHasNoSecondPath`).
2. *The backstop counts advances, judged one flush late* (superseded by the review's M1, below:
   a gap at the first flush that sees it). A record reaches the notifier as late as
   its process takes between its primitive and its `notify:`, so a shortfall is a gap only when the
   next flush finds it still not made up, a record whose epoch before is older than the first
   flush's counting for it. A process held across two flushes between its primitive and its record
   shows as a false gap and then as its record — more notices, never fewer. The count starts when
   something listens (a subscription or registration after none, or a new life of the image, whose
   epoch starts at 0), in the notifier's turn: a change no record announces between a listener's
   send and that turn is not counted.
3. *A registration's base is the stream's `seq`* (`SystemChangeNotifier latestSeq` before the
   read), which orders it exactly against the records; K.4 item 3's `base` token of the epoch and
   the hash is the tools' (WS-MV3), the registry's base its `seq` part.
4. *The kinds' names*: K.2's coarse class and package are `#class` and `#package`, so the package
   record is `#packageRecord`.
5. *One delivery per dependent per change*, from the most specific aspect it registered, not one
   per aspect: a notice per change is what K.4 item 1 counts.
6. *The origin is the change journal's writer word and the workspace handle.* K.3's "a workspace
   and its number" — the workspace's number is the endpoint's (WS-MV3 adds it to a notice); a
   tab's number is in its word. A durable session's evaluator now names its session
   (`ToolSession >> sessionNumber`), so that a tab's evaluation is `evaluation in browser session
   3`, where WS-RJ1's journal wrote `mcp`.
7. *A record carries no time* (superseded by the review's m3, below: the record reads the
   existing clock primitive as it is built).
8. *The record's package is the notifier's* (`CodeRegistry >> packageOfChange:`), from the
   package names it knows — the image's, and those its records define and remove —, since
   `PackageManager`'s turns ask the notifier and must not be asked back.
9. *`changes.subscribe` delivers every change* until the browser's views register (WS-MV2), as
   `code.subscribe` does; it is the stream's seam, not yet K.3's narrowed one.
10. *The bounds' last resort*: with no implicit registration left the oldest explicit one goes,
    told the same way; a registration a coarsened class covers is not added again.
11. *K.11's costs are not read*: no timed runs this round. Per record the matching scans the
    literal frames of two methods and looks the aspects up in one dictionary; a registration scans
    the ring back to its base.

**Seams for WS-MV2 and WS-MV3.** A tab's dependent is `CodeDependent tab: number notifying: aQueue`
and a workspace's `CodeDependent workspace: handle notifying: (SharedQueue new: CodeDependent
noticeLimit)`; a read takes `SystemChangeNotifier latestSeq` before it and registers `anAspect
addDependent: aDependent base: thatSeq implicit: true`, `watch` the same with `implicit: false`,
`unwatch` is `removeDependent:`, `watch` without items `registrationsOf:`; the notices are what the
queue holds — triples, gap marks, drops —, and the gate settles them by `SystemChangeNotifier flush`
before it drains. The registrations end at `close:` and `finish` already. A Changes view reads
`changesSince:`.

**Checks.** The image suite once under the reference executor (1 985 tests, 0 failed);
`Kernel-Tests`, `Web-Tools`, `Mcp-Server` and `Web-Server` under `--parallel` (1 311, 0 failed);
`manytalk lint corpus`; `cargo test -p manytalk` for `forged_receivers`, `run`, `journal` and `project`; the
primitives' count test; clippy and rustdoc for `manytalk`; `tools/docs_check.py`.

**The review's fixes** (the integrator's rulings, 2026-11-24 13:16).

- *M1, the private methods.* Any program could send `privateAddSelector:withMethod:` and kin, and
  the backstop caught it a flush late, after the gate's one flush. The primitives now change code
  for a `private…` method only inside the build's load step — a flag only the host sets
  (`Interpreter::set_load_step`, around `build.rs`' load step) — or for a sender whose method is one
  of `Behavior`'s, `Class`'s, `ValueClass`'s, `SystemDictionary`'s or `PackageManager`'s (either
  side; a block's home method; `mt_interp::primitives::code_change_permitted`,
  `CODE_MODIFYING_CLASSES`). Sent from anywhere else the primitive fails before effect and the
  method's body announces the change as the primitive's own selector does (`Behavior
  isCodeModifyingCaller:` tells the body which case it is in), so a program's direct `private…` send
  is announced (`SystemChangeNotifierTest >> testAProgramsPrivateSendIsAnnounced`). What remains —
  a primitive method a program compiles under a name of its own, or a method it installs into one
  of those classes, whose installation is itself announced — is the backstop's, which now publishes
  a shortfall as a gap at the first flush that sees it; a record that arrives after its change by
  the time its process takes, past a flush, shows as a gap first and is counted when it comes
  (superseded by the note "a tool call that takes long": such a change is no gap any more).
- *m1, gaps for tabs.* A counting queue keeps its last place for a gap mark, so the change it has
  no room for is marked at once (five records into a queue of three: two records and a mark, no
  flush), the registry's queues the same; and a tab's pump flushes the notifier at most every
  second while its stream is subscribed (`ToolSession >> flushStreamIfDue`), so a tab without an
  MCP endpoint beside it gets the backstop's gaps and its pending marks.
- *m2, class records and the query lists.* A class's definition, declaration, new version or
  removal names the classes whose methods it added, replaced or removed (`SystemChange >>
  classes`: the class, a new version's replaced one after it, a removal's removed one), and touches
  the implementors, senders and references lists of their methods (`CodeAspect class >>
  listsOfMethodsOf:do:`); K.2's text above is amended to match.
- *m3, the time.* A record carries when it was made, the wall clock's milliseconds read as it is
  built (`SystemChange class >> clockMillis`, the existing `clockWallMillis` primitive that
  `SystemClock` wraps; no new primitive), nil where the host serves none; it is no part of the
  record's equality (`#equalityKey`) and enters no output the reference executor's runs compare;
  `changes.changed` carries it as `time`. K.4's "when" holds.
- *m4, the view.* The dependent is the view: `CodeDependent tab:view:notifying:` beside the
  tab-level `tab:notifying:`; the registry keys dependents by owner and view, so one view's
  `removeDependent:` never drops another's, a view's queue items name it (`{ kind. change. aspect.
  view }`), the tab's limit counts all its views, and releasing the tab (its owner word, or a
  dependent without a view) ends every view's.
- *m5, the recovery's text.* The changes of classes and globals recovery does not make again —
  now also an evaluation's `primDefine:`, `primBind` and kin, which leave `#installed` entries —
  are listed in the recovery's text the model reads (`McpEndpoint >> textOfRecovery:`, at most 20),
  not only in the structured `notRecovered`.
- *n3, the stream's life: added.* `seq` goes on from the saved image's in every run, so a page's
  `since` could name a seq of an earlier run. The stream has a life — the run's start, the wall
  clock less the run's own elapsed time (`RuntimeDiagnostics heap`), kept through the run —;
  `changes.subscribe` answers `{ seq, life }` and takes `{ since, life }`, and a since of another
  life replays the whole ring after a gap mark (`SystemChangeNotifier subscribeCountingGaps:since:
  life:`, `life`).
- *n1, a limit.* The seam trusts what the image's own code tells it: a program may call
  `SystemChangeNotifier notify:` with a record of its own making, give a record `advances:` it did
  not make, or run under `ChangeJournal writer:during:` naming another writer — masking a change
  from the backstop or mislabelling its origin. These are the parties' words, as the journal's
  writer is (WS-RJ1's departure 9), not an authority; the epoch count and the journal's reader stay
  the checks.

Checks of the fixes: the image suite once under the reference executor, the changed packages under
`--parallel`, `cargo test -p mt-interp`, `manytalk`'s affected tests, clippy and rustdoc for
`mt-interp` and `manytalk`, `tools/docs_check.py`.

**The re-check's two points** (2026-11-24 13:36).

- *A late record no longer hides a later silent change.* A flush can land while a record is on its
  way — inside `PackageManager`'s class sequence, whose advances come before its one record — and
  publish its advances as a gap; counting them again when the record came let a later change no
  record announces net to nothing at the gate's flush. The notifier keeps what it published as gaps
  (`gapped`), and a record whose epoch before is older than the last check takes the advances it
  made before that check off it instead of counting them again (`SystemChangeNotifier >>
  account:`; `SystemChangeNotifierTest >> testALateRecordDoesNotHideALaterSilentChange`).
  Superseded by the note "a tool call that takes long": no gap is published for such a change, so
  there is none to take it off.
- *The exemption goes by identity.* `code_change_permitted` compares the sending method's class —
  a metaclass's instance side — by its class index with the kernel's own five classes, read from
  the globals at the run's first code-modification primitive, before anything could rebind one of
  their names; a class merely named `Behavior` is refused
  (`testAClassMerelyNamedBehaviorIsNotExempt`).
  The bodies' `isCodeModifyingCaller:` still goes by name, so such a sender ends in the body's
  error: refused, never unannounced.
- *What still reaches the exemption*: an application's extension methods on those kernel classes,
  and a method an evaluation installs into one of them (`Behavior addSelector:withMethod:`, itself
  announced), may send a private method silently. Their changes show as a gap at the first flush,
  which WS-MV3's gate treats as pending (the reviewer confirmed it).

**The batch check's two failures** (2026-11-24 17:29).

- *A record held replaced code alive.* `manytalk tests/frozen.rs`' re-form test found the first
  re-form reclaiming almost nothing: every record held the method it replaced (`previous`) and a
  class record the classes (`classes`), and the notifier's ring kept 1 024 records, so stage C's
  re-form (ADR-033, D136) found the replaced methods still referred to; a record waiting in the
  notifier's mailbox did the same for the first re-form after a recompile. A record now keeps what
  a replaced or removed method was — its source, a fresh String, its category and the names its
  literals held (`previousSource`, `previousCategory`, `previousNames`) — and a class record the
  query lists of its methods (`lists`), both read as the record is built, never the code objects;
  the ring and the dependents' notices hold light copies (`SystemChange >> lightened:`) without
  the installed method either, the source copied and the touched aspects precomputed
  (`touched`), which the registry's at-once matching reads; a subscriber's record keeps the
  installed method, as WS-MC1a's journal needs, its queue drained as the change happens.
  WS-MV2's differences and WS-MV3's notices read texts (`sourceText`, `previousSourceText`),
  never the objects. `testTheStreamHoldsNoCodeObject`.
- *`clockWallMillis` undocumented in the kernel's table*: `mt-syntax`'s corpus check reads
  `corpus/PRIMITIVES.md` for every package not `Web-*`; the System section has its row now.

## Implementation notes of slice WS-MV2 (2026-11-24)

K.9's WS-MV2 row (the administrator's decision D140; K.3): the browser's views that register, the
resync on a gap, the conflicts, origins named, the Changes view, Follow, the marks and the activity
events. Begun 2026-11-24 12:59 on WS-MV1's branch (89e4da3e), WS-MV1's review fixes merged at
4986dc34; these notes 13:55.

**What was built.**

- **The views register** (`ToolSession`, `ToolView`). `changes.watch { view, items }` replaces what
  a view of the page registered with what it shows now, the items `CodeAspect`s
  (`aspectOf:`), each view a `CodeDependent` of its own — the tab's writer and the view,
  `tab:view:notifying:`'s form — with a queue of its own (256 notices), which the session's pump
  drains into `changes.changed { view, aspect, … }` and `changes.gap { view, lost, dropped? }`. A
  registration's base is the seq the session reads before the page's reads, since the page sends
  `changes.watch` before them: a change between the two reaches the view. The browser
  (`web/mt-browser.js`, view `browser`) registers the packages, the selected package's classes, the
  shown class's definition, comment and protocols of the side, the shown method and the open
  Implementors, Senders or references list, again at every change of its selection.
- **The resync.** A `changes.gap` of the view, a registry's drop and every reconnection make the
  view register again from scratch and reload what it shows: the lists read again keeping the
  pane, the open editor checked against the image, an open list asked again; a burst of more than
  16 waiting notices is one such reload. The stream's `life` (WS-MV1's n3) goes back with `since`.
- **Conflicts.** An editor keeps its base — the method's source and epoch, the class pane's header
  and comment, *absent* for a New pane — and its unsaved text includes the Protocol field. A change
  under unsaved text, a `stale` refusal and a New pane's target made meanwhile open the compare
  view: base, theirs and yours side by side (yours and theirs as line differences to the base, an
  LCS of the lines, `lineDiff`), who changed it and when, **Keep mine** (a save on theirs as the
  base, theirs left in view), **Take theirs** (yours kept in the tab's storage, **Put mine back**)
  and **Merge** (theirs the base, yours in the editor beside the compare view). The second save is
  retired: a `stale` save opens the compare view and the page no longer re-saves with the answered
  epoch. `code.save` and `code.defineClass` take `absent: true`, applied expecting the target's
  absence in `PackageManager`'s turn — `ToolSession >> applyExpectingAbsent:change:`, WS-RJ1's
  `expecting:during:` with `ChangeJournal textOfState: #absent` — and refused
  `stale { exists: true }`;
  `code.defineClass` takes `base: { definition, comment }` and is refused `stale { definition,
  comment }` (theirs). Unsaved text survives a reload (`manytalk.browser.unsaved`, with its base).
- **Origins named** from the record's writer and its time (`originLabel`, `changedBy`: "changed by
  Claude, workspace w2, 10:42", "this tab", "an evaluation in browser session 3").
- **Changes** (`web/mt-changes.js`): the page keeps the stream (`changeLog`, the latest 1 024,
  subscribed since its last seq, read again from the ring after a gap or for a new image), lists it
  newest first by writer, and shows a change's difference to the version before (`changes.list`,
  `changes.versions` over the ring's records' `method` and `previous`). **Follow** hands the
  browser a writer whose method saves it opens as they come, while it holds no unsaved text.
- **The marks**: `changes.marks` answers what the MCP workspaces' registrations name, by owner
  (`SystemChangeNotifier aspectsWithOwnersBeginning:`, a request over `CodeRegistry`'s index), and
  the browser marks those packages, classes and methods (◆, who in the title), read when its lists
  change and every 5 seconds while shown.
- **The activity events**: the listener actor (`HttpServer`) publishes, to the counting queues the
  sessions' `activity.subscribe` gave it, a session opened (`attach:…`) and retired
  (`retireSession:`), an MCP workspace opened and closed (`addMcpWorkspace:control:`,
  `removeMcpWorkspace:`) and what the sessions note of their evaluations and test runs (started in
  `forward:…`, ended or cancelled in `deliver:`); the Processes view lists them in a section of its
  own and refreshes on each.
- **Documents**: `docs/use/web-tools.md`, ADR-008's amendment, the CHANGELOG, `docs/understand/architecture.md`,
  the roadmap, the README's status, `web/EMBED.md`, the corpus classes' comments; `WebAssets`
  regenerated (a ninth module, `mt-changes.js`).
- **Tests.** `ToolSessionTest` (7: a view's registration and its notices by another writer, a
  view's gap, the absent base of a method, the class pane's bases and a New class's, the ring's list
  and a change's versions, the marks, the activity without a listener), `HttpServerTest >>
  testPublishesTheSessionsActivityToItsSubscribers`; the browser check's `--edit` leg's
  `edit.writers` (`writers_steps`) and the mirrors' unit tests (`SeveralWritersTest`).

**Departures and readings of K, each with its reason.**

1. *`changes.subscribe` stays the whole stream; the views narrow by `changes.watch`.* K.3 has
   `changes.subscribe` push "the changes of the aspects the tab's views registered". The page needs
   the whole stream too — the Changes view lists it, Follow follows a writer through it, a stale
   save names who made theirs from it — so the stream stays every change, and each view's notices
   come on its own queue, tagged with the view, from `changes.watch`. A tab receives a change once
   on the stream and once per view that registered it.
2. *The tab's own changes reach none of its views* (WS-MV1's review fix: the dependent is the view,
   the owner the tab, and the owner's own change re-bases instead of notifying). The browser's own
   saves refresh what they changed themselves, as before; this tab's evaluations' changes, which the
   browser should follow, are applied from the stream (`origin` `evaluation in browser session
   <own>`), through the same plan as a notice.
3. *The class pane's base is the header, the comment and the deciding parts* (since the review, m5;
   at first it was compared by the session alone). The manager's prior state of a class (WS-RJ1's
   journal) holds the deciding parts, not the comment, and changing it is the journal's; so the
   session compares the header it renders, and `PackageManager`'s turn compares `{ state. comment }`
   — the state `code.class` answered when the pane loaded and the comment — before it applies
   anything (`apply:…expecting:` with a class base). A change of a part the state leaves out (a
   value class's constraint, a class-side variable's form) in the moment between the session's
   comparison and the turn is not seen. *Since the merge with WS-MV3* the class base is the entry
   `{ 'class <name>'. state. comment }` of the expectation list the MCP writes pass too
   (`ToolSession >> classBaseOf:class:`; `isClassBase:` retired for `isExpectationList:`), one
   check in the turn for both (WS-MV3's notes, "Merged with WS-MV2").
4. *The gap's resync is the view's whole reload*, not a replay: a view's queue holds notices, not
   records, and the ring's records are the stream's. A New pane's target registers nothing until it
   is saved; its absent base guards it.
5. *Merge is by hand.* K.11 says there is no automatic merge; Merge makes theirs the base and leaves
   yours in the editor with the compare view beside it.
6. *Follow follows any writer.* The Changes view offers the workspaces it has seen; the browser's
   `follow:` takes any writer word (the check follows the second tab's session).
7. *The marks are polled*, every 5 seconds while the Browser is shown and when its lists change: a
   workspace's registration announces nothing, and a registry event for it would be WS-MV3's to add.
   A protocol and a retired class are never marked; a coarse class or package registration marks
   all of it.
8. *The activity is the listener's*, which already makes and retires the sessions and hears the MCP
   workspaces open and close (WS-MC1b); a workspace's evaluations are noted where its session has a
   listener. The activity is a session's number, its role and a name, nothing of an evaluation.
9. *The registry query is a new request on the notifier* (`aspectsWithOwnersBeginning:`), System's
   one addition of this slice, beside WS-MV1's.
10. *An editor with unsaved text is never closed by a list's reload.* Before the slice another
    writer's method added to the shown class's side reloaded its protocols and showed the class
    over an open New method pane (`returnToClass`); a reload now leaves an editor with unsaved
    text — a New pane's included — where it is.
11. *The browser check's `--menus` leg refreshes the browser after the setup it makes through the
    page's client*: those are the tab's own changes, which reach none of its views (2.); the
    browser's own operations refresh what they change, as before.

**Checks** (the Mac; no timed runs). `Web-Tools` and `Web-Server` under the reference and the
parallel executor (229 tests each, 0 failed); the image suite once under the reference executor
(2 000 tests, 0 failed); every leg of `tools/browser_legs.py` on throw-away servers — the default
leg, `--edit` with `edit.writers`, `--menus`, `--reload`, `--system`, `--two-tabs`, `--inspect`,
`--regions`, `--attempts`, `--busy`, `--cancel-evaluation`, `--takeover`, `--cancel`, `--workers`
and `--actor-cycle`, all passed; `tools/tests` (586); `manytalk lint corpus`; `web/embed.py
--check`; `tools/docs_check.py`; `cli_doc_check`; `cargo test -p manytalk --test serve
serves_the_assets_from_a_directory`.

**The review's fixes** (2026-11-24 15:47; WS-MV1 merged again at 329b9598).

- *M1, a class change replaces its methods.* A new version that brings its own methods, a removal
  and a definition under the name replaced the method an editor held without a per-method record, so
  a save on the old epoch overwrote. The notifier keeps such a record's epoch under the class
  (`SystemChangeNotifier class >> replacesMethods:`, `{ className. nil. nil }`), and
  `lastChangeEpochOf:side:selector:` answers the later of it and the method's own; the page checks
  an open method editor of the class on such a notice — with unsaved text, compared, theirs read
  again (absent for a removed class: `code.source` answers `retired` for a retired version, which a
  name finds once the class is unbound) —, as it checks one on its method's own notice
  (`ToolSessionTest >> testASaveOnAnEpochBeforeANewVersionIsStale`,
  `testASaveOnAnEpochBeforeARemovalAndARedefinitionIsStale`, the reviewer's two doits).
- *m1*: a class pane's save naming a base over a class removed since is refused `stale { removed:
  true }`, never a class defined again (`testAClassPaneSaveOverARemovedClassIsAConflict`).
- *m2*: a gap of the stream, and another run of the image, make the browser resync (lists, open
  editor), since a tab's own evaluations reach no view (`changeLog`'s `reset { reason }`).
- *m3*: an editor whose base the image still holds takes the base's epoch afresh on a resync and
  when its unsaved text comes back after a reload: a restarted image counts its epochs from 0.
- *m4*: Follow browses one change at a time, the latest save waiting, and asks again after each
  read whether the editor holds unsaved text before it moves the selection.
- *m5*: departure 3, rewritten above (`PackageManager class >> classStateOf:`, `isClassBase:`,
  `commentOfTargetOf:`; `testTheManagerComparesAClassBaseInItsTurn`). **For the integrator**:
  WS-MV3's `McpEndpoint >> refusesBase:of:for:` compares a write's base in the endpoint's process
  before the call reaches `PackageManager`'s turn, the same window this slice had for a class's base;
  where a write passes no epoch or class base on to the turn, a change in that window is not seen.
  WS-MV3's files are not changed here. (Closed by WS-MV3's review and the merge: every MCP write's
  base is compared in the turn, in the expectation list the class pane's base shares.)
- *n*: Activity badged *diagnostics* and listed last; the protocol shown in a method's compare view;
  a New pane's text kept across a reload; the new-pane refusals no longer say another writer made
  the target; a class removed under a modified class pane compared, theirs removed; K.3 amended
  above; Take theirs keeps one undo per tab, a later one replacing it.

Checks of the fixes, on a fresh image of the merged tree: `Web-Tools` (132) and `Web-Server` (101)
under the reference and the parallel executor, 0 failed; the 15 legs of `tools/browser_legs.py`,
all passed, `--edit` with `edit.writers.class_changes`; the image suite once under the reference
executor (2 006 tests, 0 failed); `tools/tests/test_browser_check.py`; `manytalk lint corpus`;
`web/embed.py --check`; `tools/docs_check.py`; `cli_doc_check`.

## Implementation notes of slice WS-MV3 (2026-11-24)

K.9's WS-MV3 row (the administrator's decision D140: K1 (b), K2 (a), K3 (a), K4 (a)): Claude Code's
side of several writers on one image — the registrations, `watch` and `unwatch`, the notices and
their delivery, the gate, toolset 2's bases, the user's approval by elicitation (with WS-RJ1's held
`accept`), the watch task with the tasks extension, the hook's `notices`, the skills' rules. Begun
2026-11-24 12:59 on WS-MV1's branch (merged again at 4986dc34; main e600dd2a merged with WS-RJ1's
last commit); these notes 13:54. A.4 is amended above as built.

**What was built.**

- **Registrations** (K.2, K3 (a)). A read naming a workspace takes `SystemChangeNotifier latestSeq`
  before it (`McpEndpoint >> prepare:`) and, once answered, registers what it read implicitly with
  the workspace's `CodeDependent` (owner `workspace w…`, a queue of `noticeLimit`): `method_source`
  the method; `describe_class` the definition, the comment and both sides' protocols;
  `list_classes` the package's classes; `list_packages` the packages; `implementors`, `senders`,
  `class_references` their lists; `export_tonel` the whole class or package. A write registers its
  target from the base after it (`registerFor:`, `aspectsOf:`). `watch { workspace, items? }`
  registers explicitly (`{ class, side?, selector? }`, `{ class }`, `{ package }`), without items
  answers the registrations by kind; `unwatch { workspace, items | all }` drops them. They end with
  the workspace (`close:`, WS-MV1's `releaseDependent:`).
- **Notices** (K.4 item 1). The endpoint drains each workspace's queue at every slice into its
  pending notices (`McpWorkspace >> takeNotices:`, at most 100, the rest counted), each the target,
  the change, who (`wordsOfWriter:`: a workspace by its number, the browser by its session, an
  evaluation), when (the record's time since WS-MV1's review), seq, epoch, the new base and the new
  source or definition within 2 000 characters; a gap mark, a `{ #dropped. n }` and the feed's own
  gap (`takeGap:`) are notices too. `answer:structured:text:isError:` heads them before the call's
  own result, as many as fit 50 000 characters (200 000 for `export_tonel`) less the result and a
  margin, and delivers those (`deliver:`) once the response is sent; a cancelled call, an
  `InputRequiredResult`, a task's result and the hook's answer deliver none.
- **The gate** (K.4 item 2, K2 (a); `gate:` in `callTool:`, after the schema and J.7's files).
  `save_method`, `remove_method`, `remove_protocol`, `define_class`, `remove_class`,
  `define_package`, `remove_package`, `evaluate`, `run_tests` — and a replay naming a workspace —
  flush the notifier, drain the workspace's queue and, with any notice pending, are refused
  `dependenciesChanged` before any effect, the refusal heading the notices; a workspace whose
  approval task waits is refused `awaitingApproval` first.
- **Toolset 2** (K.4 item 3, E.10). Every write requires `workspace` and `base`: `m`, `c` or `p`,
  the epoch the read was made at, a dot and the image's hash of the target's text (a method's
  source and category, a class's definition and comment, a package record's requires and
  comment), or `absent`; `method_source`, `describe_class` and `list_packages` answer it, and a
  write's reply the new one. `refusesBase:of:for:` refuses `stale` a target whose text differs, that
  appeared or went, or whose latest change the endpoint recorded after the base's epoch
  (`lastWriters`, fed by `noteWriterOf:` from the endpoint's feed); `save_method` also hands the
  epoch to `code.save`, whose manager turn checks it again. `remove_protocol` takes `bases`
  (selector to base) for `selectors`, a `define_class` method item its `base`. `open_workspace`
  takes `client` (K.4 item 4).
- **The approval** (K.4 item 6, K4 (a); `approves:targets:yours:`, `McpApproval`). A write any of
  whose existing targets' latest change was another writer's asks the user: a form-mode dialog —
  who asks, each target with who changed it and when, the line difference from theirs to the
  write's cut to 40 lines (`McpApproval diffFrom:to:`, a longest common subsequence with one line of
  context), one choice `replace` or `keep`. Modern requests get an `InputRequiredResult`
  (`resultType: "input_required"`, `inputRequests.approval`, `requestState`); the retry's
  `inputResponses` and `requestState` (params, never arguments) consume the record and, with
  `replace` and the targets as shown (`targetsOf:unchangedIn:`), apply the write. The legacy era
  gets the server's `elicitation/create` request on the call's stream (no `mode` under 2025-06-18),
  the call in flight until the session's response (`takeClientResponse:session:`; over HTTP a
  legacy session's POST of a response is taken, 202) or ten minutes (`approvalTimedOut`). Under
  `--approval task` a request with the tasks extension is answered as an `McpTask` in
  `input_required`, which `tasks/update` answers, the workspace's gated calls refused
  `awaitingApproval` meanwhile. `keep`, `decline`, `cancel` or no answer write nothing and answer
  `declined` with `theirs`; a client that declares no elicitation is refused `approvalUnavailable`.
  `checkpoint { accept: true }` asks the same way (`approvesAccept:`) before a unit closes over the
  files that differ (WS-RJ1's held `accept`).
- **Tasks** (`McpTask`; the tasks extension, modern requests alone). `server/discover` advertises
  `io.modelcontextprotocol/tasks` when a task can come (`--watch on` or `--approval task`);
  `tasks/get` answers the DetailedTask (`resultType: "complete"`), `tasks/update` and
  `tasks/cancel` an empty result; a request without the extension is -32021 with the required
  capability, an unknown task -32602. Over HTTP `tasks/*` name their task in `Mcp-Name`. A task's
  times are ISO 8601 in UTC, `ttlMs` its wait and an hour, `pollIntervalMs` 2 000; an ended task is
  kept an hour.
- **The watch task** (K.4 item 5, K1 (b); `watchChanges:`). With `--watch on` and the extension,
  `watch_changes { workspace }` answers a task that completes with the workspace's notices named —
  `delivered: false`, the text telling Claude to report and ask, never to act unasked — or empty
  after ten minutes; a new one completes the old; the workspace's close completes it. With notices
  already pending, the watch off or no extension it answers at once (the notices heading the reply).
- **The hook** (K.4 item 7). `notices { client }`, in the read-only profile too, answers the hook's
  JSON output — `hookSpecificOutput.additionalContext` of counts and workspace numbers alone — or
  `{}`, with no report; the plugin's `UserPromptSubmit` hook calls it with `${session_id}`.
- **The host** (`crates/manytalk`): `manytalk mcp` and `serve --mcp` take `--watch on|off` and
  `--approval call|task` (`mcp::NoticeOptions`), handed to the image as `image_info`'s host pairs
  `watch` and `approval`; `image_info` names them and the write grant's holder (WS-CC2's review, n1:
  the browser tabs' alone under `--mcp-tools read`). `evaluate`'s description carries WS-K39's
  proposal as its review corrected it (`OwnershipError`, `Actor current` waiting until the limit).
- **The plugin**: the option `watch` (`off`) passed as `--watch ${user_config.watch}`; the
  `notices` hook; the workflow skill's section 10, its errors and its `allowed-tools` (with
  `watch_changes` and `notices`, read-only); the replies reference and the evals' mock at toolset 2;
  `tools/plugin_check.py` knows the option, the argument and MCP's words.
- **Tests.** `McpEndpointTest` (73 in `Mcp-Server` under both executors): toolset 2's bases and
  reads registering, the gate, `watch` and `unwatch`, the approval by retry (`keep`, a reused and a
  foreign `requestState`, `replace`, an own version asking nothing, `approvalUnavailable`), the
  legacy era's request in 2025-11-25 and 2025-06-18, the approval task (`awaitingApproval`,
  `tasks/update`, `tasks/cancel`, -32021, -32602), the watch task (working, completed undelivered,
  cancelled, refused without the extension), the hook's `notices`, `writeGrantHolder`, the dialog's
  difference. `tests/mcp.rs` over real pipes: the notices, the gate, the approval in both eras and
  the watch task with `tasks/get` and `tasks/cancel`; the project's writes at toolset 2;
  `tests/journal.rs`' harness writes through a workspace on its base; the parser's tests.
  `McpHttpTest`: a legacy session's answer to the endpoint's `elicitation/create`, POSTed as a
  response, resuming the call on its own exchange.

**Departures and readings of K, each with its reason.**

1. *`requestState` names a record, it does not carry the state.* K.4 item 6 has it carry an HMAC
   over the tool, the arguments' digest, the workspace, the seq, the target's state and an expiry.
   The image has no HMAC (WS-RJ1: no SHA-256 of its own), and single use needs a record on the
   server anyway (the multi round-trip page: integrity bounds replay, single use is the server's);
   so `requestState` is 16 bytes of operating-system entropy naming an `McpApproval` that holds the
   tool, the arguments' JSON, the workspace, each target's seq and hash and the expiry, consumed by
   the first retry that names it. Unguessable, unforgeable, bound and single-use as K asks.
2. *Notices replace `changesElsewhere`* (K.4 item 1's "becomes"): a workspace hears of changes to
   what it registered, no longer of every change by anyone; the endpoint's feed gap is a gap notice.
3. *Another writer is the record's session word* (`SystemChange >> sessionWord`): not the
   workspace's own requests or evaluations, not the endpoint's own (`mcp`: replays without a
   workspace), a recovery's or an unnamed writer's (the build's load, the boot); another workspace
   of the same Claude Code session is another writer. Only an existing target asked: a removal left
   no version; the record was the endpoint's, from its start. *Since the review (m5)* a target
   another writer removed asks before it is re-created, and the record starts from the change
   journal's (below).
4. *The base's hash is the image's `String hash`*, deterministic across images, and a method's
   staleness also the endpoint's record of a change after the base's epoch (A then B then A by
   others is stale); a class's or package's by the same record, the notifier keeping no class
   epochs.
5. *The plain call is the default, the task the host's choice* (`--approval task`), until the
   administrator's session confirms which shows the dialog (K.11); a request without the extension
   asks on the call even under `task`.
6. *A watch task with notices already pending is not made*: the call answers at once and delivers
   them, which tells Claude sooner than a task completing at once.
7. *The hook's answer is the hook's JSON*, `{}` when nothing changed — the no-op output of the
   hooks page — rather than no content, so that the hook never reads an empty answer as a failure.
8. *`define_package` takes `base: "absent"`*: a package that exists is refused by the manager
   anyway; `remove_package`'s base comes from `list_packages`. *Amended by slice WS-K42
   (2026-11-25):* on the base `list_packages` answered, `define_package` redefines an existing
   package — its comment and requirements — as K.4 item 3 has it (its implementation notes below).
9. *The watch option is a string*, `on` or `off`, without `options` (which keeps a plugin from
   loading before Claude Code v2.1.271); the binary takes `true` and `false` too and a placeholder
   left unexpanded as `off`, so that the server starts all the same.
10. *A workspace gets the sources writer only when it is an actor's reference*: a test's
    `SourcesWriter` cannot cross into the workspace's Task (the endpoint's own session writes).

**What the record does not settle, read by the administrator's Claude Code session** (its steps
kept outside the repository; no agent ran Claude Code): whether an `InputRequiredResult` on a plain
`tools/call` shows the dialog and comes back as a retry, else whether the task fallback does; when
a task's result reaches the model mid-turn and whether an idle Claude woken by one reports and
asks; whether `${session_id}` reaches an `mcp_tool` hook's input and `${CLAUDE_SESSION_ID}` the
skill's text, and how `${user_config.watch}` is substituted.

**Left for others.** The browser's views registering, its compare view and the "Load from disk"
of K.8 (WS-MV2, WS-MV5); `adopt_changes` (WS-MV5); a tab's change heading Claude's notices is
already delivered by WS-MV1's registry. K.11's costs — memory per registration, a reply's notices,
the base's states — were not read: no timed runs this round.

### After the review (2026-11-24)

The review asked for M1–M3 before the merge and for m1–m6, n1 and n2; the coordinator added
WS-MV2's review's m5 for the MCP writes. What changed, and what was read for it:

- **M1: an evaluation does not launder another writer's version.** At the one install point
  (`Behavior >> primAddSelector:withMethod:` and `primRemoveSelector:`, D141's single path) an
  install or removal made under the writer `evaluation in workspace w…` — a workspace's evaluation
  or test run — whose method's latest change was another writer's is refused before any effect
  with `CodeChangeConflict` (System), naming the method and its writer
  (`SystemChangeNotifier class >> conflictOfEvaluationIn:selector:`, from the notifier's new record
  of each method's last writer, a request answered after every change notified before it). An
  evaluation's own `PackageManager apply:` asks the same before its request. A browser tab's
  evaluation, the tools' turn (whose writes ask by elicitation), the build's load, a recovery
  (`recovery`), the endpoint's own (`mcp`, `tools`) and a transaction (refused there anyway) pass.
  Claude then saves with `save_method` on that base, which asks. `testAnEvaluationDoesNotReplace…`
  (the probe), `SystemChangeNotifierTest >> testAWorkspacesEvaluationDoesNotReplace…`.
- **M2: notices in batches that fit the client.** Claude Code passes an error result's text as the
  tool's error message and keeps one longer than about 11 000 characters only in its first and
  last 5 000; it saves a successful result over 50 000 characters to a file (its MCP page, "MCP
  output limits and warnings", read 2026-11-24; the default token limit, 25 000, is larger than
  either). So a reply's text — its own report measured first — heads notices only within 9 500
  characters for an error result and 45 000 for a success (190 000 for `export_tonel`, E.6);
  only the notices a reply shows count as delivered, the rest wait under `noticesWaiting` and the
  gate holds for the next batch; a notice too long for any reply goes without its source (`cut`),
  so that every reply delivers at least one. The refusal stays an error result: a success would
  keep 45 000 characters whole, but the model must read that the call was not carried out, and
  the batches bound the cost. `testManyNoticesComeInBatches…`: forty notices of 400-character
  sources, each refusal within the limit, the gate holding until the last batch.
- **M3: the dialog's limit, documented** (SECURITY.md, the guide's section 12, the workflow
  skill): Claude Code's `Elicitation` and `ElicitationResult` hooks and the Agent SDK's
  `onElicitation` callback can answer or change the dialog's answer without showing it (its MCP
  page: "To auto-respond to elicitation requests without showing a dialog, use the `Elicitation`
  hook"; its hooks reference: `action` accept, decline or cancel with the form's `content`; both
  read 2026-11-24), from any settings scope, another plugin or a repository's committed settings,
  and a model in `bypassPermissions` mode can write one; K4's "the answer reaching the image, never
  the model" holds only where none answers. The administrator decided the stronger path as D142 —
  approvals in the browser page beside the dialog, a per-image setting requiring it —, a follow-up
  slice; its answer will enter through `McpEndpoint >> settle:decision:answer:for:`, the one path
  every answer now takes (the legacy response, `tasks/update`; a retry records its decision in the
  approval the same way, `McpApproval >> decide:`), so that the record and its use need no rework.
  The skill now forbids writing or suggesting such a hook or a mode that skips the user's prompts.
- **m1**: a write resumed by a legacy response or `tasks/update` runs J.7's files check and the
  gate again before its handler (`resume:`); a call cancelled while its legacy question waits
  drops its approval, so a later yes writes nothing. Two tests from the probes.
- **m2**: `checkpoint`'s accept is bound to the files' contents: the host's comparison answers a
  `digest` — SHA-256 over every differing path with its hash now, a removed one marked
  (`journal::digest_of`) — which the approval keeps and the unit's close requires; a file edited
  after the dialog is asked about again (`tests/journal.rs`).
- **m3**: the dialog shows every target's difference (`proposedTextOf:for:` per target, up to
  eight targets, 40 lines in all, at least six each); a declined answer's `theirs` names each.
- **m4**: the task path asks only a client that declared elicitation; without it the write is
  refused `approvalUnavailable`, no task made.
- **m5**: a replay is made under its entry's writer (`ToolSession >> writing:during:`), no longer
  as `mcp`; a target another writer removed asks before a write re-creates it; the host hands the
  image, in the journal's start record, the latest writer of each target the session's journal
  names — the session before's for a new session, as of the unit recovered to after a recovery or
  a rewind (`journal::read::last_writers`) — and the endpoint restores its record from it
  (`restoreWriters:`), epoch 0 and "before the restart". A workspace's writes are restored too:
  its handle does not outlive its image, so after a restart Claude is asked again about what it
  wrote itself — the safe side, to be weighed against its noise in the administrator's session.
- **m6**: the administrator's session steps (outside the repository): C3 with the watch off so
  that the hook's reminder shows, a step to look for `Elicitation` hooks, `--debug`, a check that
  the model never sees a `requestState`, and the negotiated revision recorded.
- **n1**: a task answers only the client that made it — the transport and the `clientInfo` name
  of its requests, a name and no credential (over HTTP every holder of the token is one client,
  D.3); `awaitingApproval`'s text no longer names the task id (the structured task fields still
  carry it, which the extension requires).
- **n2**: a call answered after 110 s — Claude Code moves a call still running after two minutes
  to a background task whose result arrives as a task notification (its MCP page, "Automatic
  backgrounding of long tool calls") — delivers no notice.
- **WS-MV2's m5, for the MCP writes: the base compared in the manager's turn.** Before its bases
  are checked a write reads what it expects of each target as the manager reads it for a change
  (`PackageManager class >> stateTextOf:`, a request), and its request carries the list of
  `{ key. state }` pairs (`ToolSession >> expecting:during:`, `PackageManager >>
  expectationOf:in:`); the turn refuses a change whose target is no longer in that state as
  `stale`, "changed after its base was checked". A change landing between the check and the turn
  is refused; one landing before the check fails the check. `testAWritesBaseIsComparedInThe…`.

The review's n3 (a merge commit's subject) is the coordinator's. Tests now: `Mcp-Server` 81,
`SystemChangeNotifierTest` 20; `tests/mcp.rs`' leg has A's evaluation refused and A's save asked;
`tests/journal.rs` the accept's digest and the restored writer.

### Merged with WS-MV2, and the re-review (2026-11-24)

- **One check in the turn for the page and the MCP endpoint.** WS-MV2 compared a class pane's base
  `{ state. comment }` in `PackageManager`'s turn; this slice compared every MCP write's base there
  as a list of `{ key. state }` pairs. Merged, there is one form, the *expectation list*
  (`PackageManager class >> isExpectationList:`): entries `{ key. state }` and, for a class bound
  to its name, `{ key. state. comment }`, the key as `keyOfChange:` writes it. The turn takes the
  entry for its change's target (`expectationOf:in:`; a replay's single text stays as WS-RJ1 made
  it) and compares the state and, for a class, the comment (`expectation:metBy:for:`), refusing
  `stale` with the wording of the case (`staleTextOf:expected:now:`). The page's class base is the
  entry `{ 'class <name>'. state. comment }` (`ToolSession >> classBaseOf:class:`), so that a
  method change in the same request finds no entry and expects nothing; the endpoint's entries come
  from `PackageManager class >> expectationOf:`, which reads a class's state and comment in one
  turn. WS-MV2's per-method epochs (a class record staling its methods) and `classStateOf:` stand.
- **An evaluation cannot pose as another writer** (the re-review's probe: `ChangeJournal writer:
  'tools' during: […]` installed over another's method and the save after it asked nothing).
  ChangeJournal's three bindings — the writer, the origin, the tools' flag — are
  `ChangeJournalBinding`s, whose `value:during:` refuses to bind another value with
  `CodeChangeConflict` while the current writer is a workspace's evaluation or test run
  (`ChangeJournal isWorkspaceEvaluation`), before the block runs; the binding reached through
  reflection (`classVarNamed:`) is the same object. `origin:writer:throughTools:during:` now binds
  the writer innermost, so that the manager's turn of an evaluation's own `apply:` binds the
  origin first. The host's, the endpoint's and the tools' code bind in their own processes and are
  never refused. A consequence: tests that set the writer themselves (the kernel's notifier tests,
  `McpEndpointTest`'s other writer) fail when run by a workspace's `run_tests`; `manytalk test` runs
  them. `testAnEvaluationCannotPoseAsAnotherWriter` (the probe, the reflective form, another origin).
- **What is refused is methods.** The install point's check covers a method's install and removal.
  An evaluation's class-level change over another writer's version is not refused yet (below).

**Follow-ups** (for WS-MV3b, with D142's browser approval; all three closed by it, its notes
below):

1. *Class-level changes from an evaluation* over another writer's version — `primDefine:`,
   `primBind`, `primUpdate:`, `Smalltalk at:put:` and `removeKey:`, a `PackageManager apply:` of a
   class definition — are not refused; nor is an install from an actor the evaluation spawned,
   whose turns start with no writer (read 2026-11-24: an actor's turn answers `ChangeJournal writer`
   nil), or a direct `privateBind:` of the binding, a private method.
2. *D142's browser answer* fits a held call — the legacy era's request, an approval task — through
   `settle:decision:answer:for:`, but not the default 2026-07-28 retry, where no call is held while
   the user answers: the answer must wait for the retry (the approval's `decision`, which the retry
   then consumes) or the design must hold the call, a design step of its own.
3. *n1*: a task is tied to its client by the transport and the `clientInfo` name alone — a name,
   no credential; over HTTP every holder of the token is one client (D.3).

**Merged with WS-MV1's batch fix (d1c1d3bc).** A dependent's notice is now a light record, holding
no method: a notice's source came from the record's method (`addMethodVersionOf:to:`), so the
notices lost it — the pipes leg found the notice without `mcpPipe ^ 2`. It reads the record's text
now (`SystemChange >> sourceText`), and the package of a change its `categoryName`; the gate and
its delivery are unchanged (the notice is the same, with its source). WS-MV2's `changes.versions`,
in this branch since the merge, read the ring's light records' `method` and `previous`: it answers
their texts now (`sourceText`, `previousSourceText`). `testTheGateHoldsACodeCall…` asserts the
source.

## Implementation notes of slice WS-MV5 (2026-11-24)

K.9's WS-MV5 row under K6 (b) and K7 (a) (the administrator's decision D140): the base and the
compare before every write, the poll that feeds the registry, `adopt_changes` and **Load from
disk…**, and two processes on one project — C.3's lock a marker, the second process read-only.
Begun 2026-11-24 18:42 on main 78c41bb6; these notes 19:39. C.3, C.5 and F.4 are amended above
as built, and ADR-021 D.6.

**What was built.**

- **The bases and the compare** (`crates/manytalk/src/sources.rs`, K.7). Under every sources root
  a command grants (`--project`, `--sources-dir`) the host keeps each Tonel file's base: its bytes
  when the grant was made — every file read right before the build reads them —, then each write of
  the image's and each file the image took in. Before every `fileWrite` into the root, synchronous
  or submitted, the file is compared with its base: one that changed, appeared or went is refused
  (`conflict: …`), never overwritten; a read-only process refuses every write (`readOnly: …`). A
  write in flight is noted and becomes the base once it succeeded, as the journal's follow does.
- **The poll's host half**: two host primitives, std alone (no file watcher, no foreign function;
  `corpus/Web-Server/PRIMITIVES.md`, `SystemSources`): `sourcesDiverged` answers the files that
  differ from their bases with both texts, at most 8 MiB of texts a poll (the rest listed without
  them; since the review 16 files and 2 MiB, the rest deferred), and the read-only floor's words; `sourcesRebase` makes a file the image took in its base
  again when it still holds the bytes the image read — and the journal's J.7 expectation with it
  (`Journal::rebase`).
- **The poll in the image** (`SourcesWriter`, K.8). In the sources writer's turns, so that a poll
  never meets the writer's own write: each differing file cut into chunks — its base's and the
  disk's — and compared with the image target by target: a method (the chunk's source and
  category), a class's header (its comment and definition), a package's record. A target whose
  disk version differs from its base and from the image is a change on disk — `disk` when the image
  still holds the base's version, `both` when the image changed it too —, published once per disk
  version as a record of the writer `disk` (`SystemChange onDisk:…`, the kinds `methodOnDisk`,
  `classOnDisk`, `packageOnDisk`: no method change, no epoch, no last writer, no journal entry), so
  that the registry notifies every workspace and view that registered the target (`CodeAspect
  class >> aspectsTouchedBy:packageOf:`'s branch for them). A file whose differences are none of
  the image's is its base again. The MCP endpoint polls before every call (`pollDisk`, waited for,
  the notices settled when it published any, so that they head that call's reply); a connected
  tab's session sends the writer `pollIfDue` every two seconds, which polls at most every two
  seconds per image whatever the tabs.
- **The refusal before effect.** Every code change of a session — the browser's and the MCP
  endpoint's own — first asks the writer (`refusalForTargets:`): `readOnly` in a read-only process,
  `conflict { files }` for a class or package whose file changed on disk, polled now.
- **Taking files in.** `code.diskChanges { paths? }` lists what differs; `code.loadFromDisk
  { files: [{ path, hash, keep? }] }` takes the disk's versions in through PackageManager under the
  session's rules (B.5's refusals) and the writer `disk` — classes defined or changed first, then
  the methods saved, then those removed (not one the same load saves in another file), then the
  classes removed — for a file still holding the bytes the caller saw (else `changedAgain`), keeping
  as the image's the targets changed in both that `keep` names, which are then written over the
  file; the writer takes the file as its base again (`adopted:hash:keep:`). `adopt_changes
  { workspace, paths?, keep? }` (a new tool, toolset 2 kept) asks the user first, by elicitation on
  WS-MV3's path (`McpApproval`, `ask:for:`; answered through `settle:…`), the dialog naming each
  target, what is taken and the difference from the image's version to the disk's, bound to the
  files' hashes; it is held by the notice gate (K.4 item 2) and its reply heads the notices the
  adoption made. `image_info` lists `diverged` and `readOnly`.
- **The page** (`web/mt-browser.js`): a bar above the browser's status line names the files changed
  on disk, read again whenever the stream brings a record of the writer `disk`; **Load from disk…**
  opens a dialog of each target's difference, a target changed in both kept when ticked, Load
  taking the rest in. A server that serves the project read-only shows a banner naming the writer
  (`session.attached`'s `readOnly`).
- **The lock as a marker** (C.3, C.5 as amended; the slice's last commit, as K.9 asks):
  `ProjectLock::take_or_mark` under every `--project` of `manytalk mcp` and `manytalk serve`, a
  browser-only server's included; the holder writes; another start serves read-only (`Floor`): no
  journal, no removal of temporaries, an image of its own, the sources' bases refusing every
  write. The holder describes itself in `build/mcp.writer` — `manytalk mcp` over stdio, `manytalk
  serve` and its port —, which a read-only process names.
- **Tests.** Rust: `sources.rs`' three (the compare after the image's own writes, a hand edit, an
  appeared and a removed file; the poll's two texts and the rebase; the read-only floor), the lock's
  (`the_lock_is_held_once_and_marks_a_second_process_read_only`), `project.rs`' read-only image;
  `tests/mcp.rs`: `a_file_changed_on_disk_is_noticed_refuses_writes_and_is_adopted_only_on_the_users_yes`
  (the notice, J.7's refusal naming `adopt_changes`, a write through an evaluation refused by the
  host, `diverged`, `keep` and `adopt`, a later save asking the user and written) and
  `two_processes_one_writes_one_reads_and_a_killed_writer_frees_the_lock` (`readOnly` in
  `image_info` and in a save's refusal, an evaluation running, the writer's write seen as
  `diverged`, the writer killed, the next start writing and taking the lock over naming it, the
  reader still read-only, its own image removed); the locked project's leg updated (a second start
  read-only, exit 0); `tests/serve.rs`: `a_hand_edit_refuses_the_browsers_save_until_load_from_disk_takes_it_in`
  and the lock's leg (a browser-only second server read-only — its session says so, its save
  refused —, a `manytalk mcp` read-only), the serving line's leg (a browser-only server takes the
  marker). Corpus: `SourcesWriterTest` (6: the poll target by target and its announcement once, a
  write refused and the warning's words, a target of both, a file taken in and a kept target
  written, the read-only floor, the header's and the metadata's reading), `ToolSessionTest` (2: a
  save refused `conflict` and Load from disk's operations; every change refused `readOnly`),
  `McpEndpointTest` (1: the notice, the refusal, `diverged`, `adopt_changes`' dialog, keep and
  adopt). The browser check's leg `--disk` (a scratch sources directory `browser_legs.py` makes).

**Readings of K and departures, each with its reason.**

1. *The compare is per file, the targets per chunk.* Under K6 (b) K.7 compares a file with its base;
   (a)'s chunk merge is not built. A file changed on disk refuses every write of it — J.7's refusal
   is per file too —, while its notices, `diverged` and the adoption name targets.
2. *The base is read at the grant, right before the build*, not from the bytes the build read
   (which the build does not keep): a file changed between the two shows as a difference whose
   targets the image holds already, and the first poll takes it as its base.
3. *Under the change journal the refusal is J.7's* (`filesChanged`, which runs first), whose text
   now names `adopt_changes` for files no unit holds; without a journal (a browser-only server, a
   read-only process) it is the session's `conflict`. A rewind's files keep `rewind_image` (K.8).
4. *A change on disk is no code change*: new record kinds, not `#methodChanged` with the writer
   `disk`, since the image did not change — an epoch, a last writer or a journal entry would be
   false. The adoption's own changes are ordinary code changes of the writer `disk`.
5. *The adoption's writer is `disk`*, so that a later write over an adopted target asks the user as
   over any other writer's version (K.4 item 6) — the safe side, also when the file was Claude
   Code's own `Edit`.
6. *"Chosen one by one" over MCP is `keep`*, the targets changed in both whose image version stays,
   shown per target in the one dialog the user answers: WS-MV3's approval asks one choice, and its
   path is WS-MV3b's to change. The page ticks them one by one.
7. *Not taken in*: a package's record (no PackageManager change for an existing package's record)
   and a file the poll could not hand over (past 8 MiB, no UTF-8, no Tonel) — refused, "restart from
   the files". Since slice WS-K45 a package's record is taken in, as a redefinition (WS-K42's
   change); the file the poll could not hand over is still refused.
8. *A class header's image version is its rendering*: a header the image never wrote may count as
   changed in both for its formatting alone; the choice shows both.
9. *A read-only process may take files in* (it writes none), never `keep` there. It does not take
   writing over when the writer ends — K.7's take-over is not built —: the next start writes.
   *Changed by slice WS-MV10:* it takes writing over when the writer ends (its notes).
10. *`mcp.lock` keeps the pid alone*; what the holder is goes to `mcp.writer` beside it, so that the
    lock's readers, WS-K35's Windows arm and the documents stay as they were.
11. *A host primitive's failure carries no reason into the image*: the sources writer asks the floor
    and the poll why a write failed, for its warning.
12. *The writer's image path is unchanged*; a read-only process builds and loads
    `build/<name>.readonly-<pid>.mtimage`, removed at its stop and, after a kill, by a later start.
13. *`adopt_changes` joins the notice gate's tools* (K.4 item 2 names it): one word in
    `McpEndpoint class >> gatedTools`, WS-MV3b's.
14. *The browser has no menu entry*: the bar shows Load from disk… whenever something differs.

**The poll's cost, untimed** (no timed runs this round). A poll lists the root and each package
directory and `lstat`s every Tonel file; a file whose size or modification time differs from its
base is read and hashed (SHA-256); a differing file's two texts, at most 8 MiB a poll, cross into
the image, which cuts both into chunks and compares each changed chunk with the image's method. It
runs before every MCP call — under the journal beside J.7's own walk, two walks a call — and every
two seconds per image while a tab is connected. A code change's check polls the class's file and
its extension file in every known package directory, two paths a package, a missing one a failed
`lstat`. The bases hold the sources root's bytes in memory. A large root's reading on a quiet
machine is left to WS-MC4's Windows visit and a later round.

**Checks** (the release machine, 2026-11-24 19:50, shared with other slices; no timed runs):
`cargo test -p manytalk` — the binary's 109 unit tests, `tests/mcp.rs` 18, `tests/serve.rs` 37,
`tests/journal.rs` 5, `tests/project.rs` 5, `tests/cli.rs` 4 —, `mt-interp`'s primitive table and
`mt-tx`'s effect classes; the image suite once on a fresh image under the reference executor
(2 035 tests, 1 905 passed, 130 skipped, none failed), `Web-Tools`, `Mcp-Server`, `Web-Server` and
the notifier's, registry's and manager's tests under `--parallel` (376 passed); `manytalk lint
corpus`; the browser legs default, `--edit`, `--menus` and `--disk` on the release binary; clippy
(`-D warnings`, all targets) of `manytalk`, `mt-interp` and `mt-tx` for macOS and of `manytalk` for
`x86_64-pc-windows-msvc`, rustdoc (`-D warnings`) of `manytalk` for both, rustfmt;
`tools/docs_check.py`, `tools/cli_doc_check.py`, `tools/plugin_check.py` (all ten checks) and the
tools' tests of the browser check, the release gate, the plugin check and the documents' checks.

**For the others.** WS-RJ2's supervisor wraps the body as it is: `Body` gains `read_only`, which the
front sets from the lock's floor; a read-only child opens no journal. WS-MV3b's browser approval
answers `adopt_changes`' approval through `settle:…` as it answers a write's.

### After the review (2026-11-24)

The review asked for M1 and M2 before the merge, strongly advised m1 and m2, and noted n1 to n4 and
m3, the seam with WS-RJ2. What changed (these lines 20:2x):

- **M1, an adoption the journal did not follow.** `adopted:hash:keep:` polled first, and the poll's
  own rebase of a file whose code the image now held — which leaves the journal where it was, since
  42b174e8 — answered `adopted`, so that under the change journal the next save of the class was
  refused `filesChanged`, pointing back to `adopt_changes`. The adoption now always takes the file
  in as an adoption (`adopt:hash:`, `sourcesRebase` with its journal flag), whether the poll found
  something left or not; `tests/mcp.rs`' disk leg passes at HEAD again, and `SourcesWriterTest`
  checks the adoption is recorded.
- **M2, the compare's cost.** The per-file compare files every chunk once — dictionaries keyed by a
  method's side and selector, the image's methods too — and compares each key once: linear in the
  file's methods, where a `detect:` per key and an `includes:` per chunk made it quadratic. A poll
  asks the host for hashes first (`sourcesDiverged` without texts) and for texts only of the files
  not compared at the same file hash, base hash and code-modification epoch, which it keeps; the
  host hands over at most 16 files' and 2 MiB of texts a call beyond its first file, the rest
  `deferred` — listed, their writes refused, compared at a later poll. An unadopted edit then costs
  a poll a read and a hash on the host's side and no comparison until something changes.
  `SourcesWriterTest` bounds it by operation counts (`compareSteps`): a 50-method file with one
  edit compared in at most 4n + 20 steps, a second and a third poll in none; a poll of two files
  under a one-file bound compares one, the next poll the other. The file had 300 methods first,
  which overflowed barrier-verify's log under `MANYTALK_GC_STRESS=10000` (ADR-033 B.8; batch E3's
  full check): not the compare's scan, but its 300 selectors new to the image, each interned by
  `asSymbol` with the sorted symbol table's later entries shifted by one (ADR-023 D.3) — up to the
  whole table a Symbol, recorded stores with no allocation between them, so all in one interval
  (with the selectors interned before, two cuts of the 300-method file and their compare stayed
  under the test's own set-up interval). A real file's selectors are mostly the image's already (a
  lookup, no store) and its new ones few; the test's size was the cause, so it shrank and its bound
  stays.
- **m1, the compare's window.** Under a sources root's bases the host writes the file itself
  (`Sources::write_checked`; a submitted `fileWrite` falls back to the synchronous path for it):
  compared, the temporary written and synced, compared **again right before the rename** with the
  replaced file kept open, renamed, and the replaced bytes read again through that handle — put
  back, and the write refused, when they changed in place. The review's editor probe, which saves
  the moment the image's temporary appears, keeps its edit now. What remains is a rename by another
  process in the moment between the last compare (a read of the file) and this rename; SECURITY.md
  and ADR-021 D.6's amendment say so instead of "microseconds".
- **m2, a class file moved.** A class file moved to another package directory (`git mv`) and taken
  in is one change: the class's removal and the removals of the methods its file holds where it went
  are kept (`ToolSession >> movesIn:`, the writer's `classFileOf:except:` after a full poll and
  `methodKeysIn:`) and count as taken in (`adopted:hash:keep:taken:`); a method saved from another
  file of the same load is no longer removed after it (the keys were Arrays, which a Set did not
  match; they are Strings now). `ToolSessionTest >>
  testAClassFileMovedToAnotherPackageDirectoryIsOneChange`.
- **n1**: on a file system that ignores case (probed at the grant) a path is its base's whatever
  its case, so a case-only rename leaves no phantom. **n2**: a file's stamp is its size, its time
  and on POSIX its inode and change time, which `cp -p`, `rsync -t` and `touch -r` cannot set back;
  on Windows std gives the size and the time alone, a stated limit; a write's stamp is read through
  the temporary's own handle after the rename, never from the path. **n3**: only the writer removes
  the images of gone read-only processes, and the temporaries; a read-only process removes no file
  but its own image, as SECURITY.md now says. **n4**: `adopt_changes`' `approvalUnavailable` says
  "to take what changed on disk into the image" (one clause in `ask:for:`, WS-MV3b's).
- **m3, WS-RJ2's seam**: a note for WS-RJ2's author, kept outside the repository — `take_or_mark`
  and `Floor` for the supervisor's parent, the read-only word on the child's start line into
  `Body.read_only` and `serve_with`'s `read_only`, the child's own image named by its pid and removed
  at its stop, a dead child's removed by the parent at the restart (`project::readonly_image_of`).

Checks after the review (the release machine, 2026-11-24 20:39; no timed runs): `cargo test -p
manytalk`, every binary (the unit tests 111, `tests/mcp.rs` 18, `tests/serve.rs` 37,
`tests/journal.rs` 5 among them); `Web-Tools`, `Mcp-Server`, `Web-Server` and the notifier's,
registry's and manager's tests under both executors (379 each); the image suite once on a fresh
image (2 038 tests, 1 908 passed, 130 skipped, none failed); `manytalk lint corpus`; the browser
legs `--disk` and `--edit`; clippy (`-D warnings`, all targets) of `manytalk` for macOS and
`x86_64-pc-windows-msvc`, rustdoc for both, rustfmt; `tools/docs_check.py`, `tools/cli_doc_check.py`.

## Implementation notes of slice WS-RJ2 (2026-11-24)

J.9's row for WS-RJ2 (J.6; the administrator's decision D122: J4 (a), J5 (b)): `manytalk mcp` as a
supervisor and `serve --project --mcp` supervised, the listener and both tokens held across a
restart. Begun 2026-11-24 18:46; the design below 18:58, before the code.

**The design.**

- *Two processes of one binary.* The process the client or the person starts is the **parent**;
  it re-executes its own binary (`std::env::current_exe`) with the same arguments and
  `MANYTALK_SUPERVISED=mcp` or `serve` in the environment, and that **child** runs the body
  (WS-MC1b's seam, `mcp::body`; `serve`'s body likewise). The parent holds what outlives an image:
  the client's channel (standard input and output), the project's lock (WS-MV5's marker), the
  signals, `--trace-file`, and under `serve` the listening socket, both tokens and their files.
  The child takes none of them; it ignores `SIGHUP`, `SIGINT` and `SIGTERM` (D127's handler, its
  flag unread: a terminal's Ctrl-C reaches the whole process group, and the parent decides) and
  stops when its standard input ends, so that a parent's death leaves no image behind.
- *The pipe pair* carries lines with a two-byte prefix: `m ` a message of the client's or for it,
  `c ` a control line (JSON), `h ` a health line (JSON). The first line to a child is `c
  {"start":…}`: under `serve` the two tokens, the port and the hop's two secrets (below) — through the
  pipe, never on a command line. The child answers `c {"ready":…}` once it serves, with the unit
  its journal recovered to, and `c {"stopped":…}` at a clean stop.
- *The watchdog* (J.6). The child's reporter thread writes a health line every 200 ms from
  `HostProgress` — the phase, the slices, how long since the last slice ended — and whether a
  safepoint round is open (`SharedHeap::in_progress`, a collection's; no flag of `mt-heap`'s is
  needed: J.9's "a flag of `mt-heap`'s" is the handshake's round, readable from any thread). The
  child is hung when no line comes for 5 s, or while it serves when no slice ended for 10 s with
  no round open (a round extends it to 120 s), or when a request gets no answer within its own
  deadline: 30 s for a browsing call, `evaluate`'s `timeoutSeconds` and 30 s, `run_tests`' cap and
  30 s; a call naming a workspace counts from the moment the call before it in that workspace was
  answered (one call at a time is in a workspace's session, C.4); every deadline is held while
  the child builds or loads and while a request of the server's to the client (an elicitation) is
  unanswered, and a progress notification for a call extends its deadline. Debug builds, which
  the tests run and Claude Code does not, have three times as long. The numbers are judgements
  (J.11).
- *A crash or a hang*: the child is killed (`Child::kill`: `SIGKILL`, `TerminateProcess` on
  Windows) and waited for, and a new child starts; its body opens the journal, which recovers the
  session to the last closed unit (J.4, WS-RJ1), and serves. Every request in flight is answered by
  the parent once the new child is ready: a `tools/call` with a tool error (`isError`, tag
  `restarted`) saying that the image crashed or hung and was recovered to unit *n*, that the next
  reply carries the recovery's report and that the workspaces are closed; any other request with
  JSON-RPC's internal error. The parent composes them — the request's id and era are all it needs
  — so that a request whose connection the dead child held (HTTP) is answered too. Lines the client
  sends meanwhile wait in the new child's input. A legacy client's `initialize` and
  `notifications/initialized` are sent to the new child first, the response to the parent's copy
  swallowed, so that its session goes on with the capabilities it declared. The new image's
  endpoint answers an unknown handle "closed: the image restarted" (the host's word `restarted`,
  which `image_info` shows). Three restarts within ten minutes stop the restarting: the requests in
  flight are answered so, and the parent exits 1. A first start that never got ready is no
  restart: the command fails as before.
- *The listening socket across a restart* (J5 (b)) — **std alone, no foreign function**. The
  parent binds 127.0.0.1:`<port>` once and keeps it; each child binds a private listener on
  127.0.0.1:0 in the host (Rust), adopted into `mt-net`'s handle table
  (`ServicePool::adopt_listener`, new) and handed to the setup doit as a handle beside the public
  port, which the image's `Host` and `Origin` rules and URL name (`McpHttp serveOn:listenerHandle:…`;
  `HttpServer >> adoptListenerHandle:` was there). The parent accepts each connection on the public
  port, connects to the child's private port and copies the bytes both ways (two threads a
  connection; a half-close is passed on, so that a closed stream still cancels its request, C.5).
  The hop is authenticated (as fixed after the review, M1, below): the parent sends a per-child
  secret first, which `mt-net` reads before it writes the child's greeting, a second secret, and the
  parent forwards nothing until it has read that; so that no process that connects to the private
  port learns the greeting, and one that bound a dead child's private port — or took it on Windows
  by `SO_REUSEADDR` — never receives a client's bytes or tokens. While
  no child is ready a connection waits at the parent. A `POST /mcp` whose child died before a byte
  of its response came back is answered by the parent as above. The alternatives weighed: the
  child inheriting the public socket at spawn (std puts a socket only on a child's standard input,
  output or error, which the pipe pair needs, and on Windows needs `WSADuplicateSocket` or an
  `unsafe` conversion of a socket to a handle: a foreign function, the administrator's decision)
  and the bytes multiplexed over the pipe pair (a virtual socket kind in `mt-net`, its flow control
  per connection: larger, and the kernel's loopback does it).
- *The crash edge WS-CC2 found* (a start by hand after a crash recovers the session, then ends it,
  and the offer is lost): a clean stop whose start recovered with entries offered, whose report no
  reply carried and after which nothing was journaled, writes no `stop` line, so that the next
  start continues the session; and a start that finds the journal ending with such a recovery's
  start unit recovers to the unit that recovery recovered to, so that the same entries are offered
  again — until a session's reply carries the report.
- *The writer's marker* (D140 K6 (b), WS-MV5): the parent takes it and holds it across every
  restart, so that no other process takes writing over meanwhile; the child takes none and is
  told by the start line whether it writes.

**What was built** (19:36).

- **The supervisor** (`crates/manytalk/src/supervisor.rs`, new). The roles and `MANYTALK_SUPERVISED`; the frames
  of the pipe pair; the child's side — the demultiplexer of its standard input (messages fed to the
  channel, `t` lines' lengths, the start line, `stop`), the reporter thread (health lines, `ready`
  with the recovered unit and, under `serve`, the private port), the `mcp` child over a fed channel;
  the parent's side — the children started and their pipes' threads, the watchdog (`Watch`), the
  requests in flight and their deadlines per workspace (`Tracker`), the answers it composes, the
  restarts and their limit, the `mcp` parent's loop over the client's channel and the signals, and
  `serve`'s held port (`serve_http`: the acceptor, one thread pair a connection, the greeting read
  and compared in constant time, a half-close passed on, a `POST /mcp` kept to be answered should
  its child die, a request's deadline read there too).
- **`manytalk mcp`** (`mcp.rs`): the front is the parent — its lock, signals, leftovers and trace
  as before, then `supervisor::mcp` —, and `child` runs `body` unchanged over the channel its pipe
  feeds; `HostProgress` reads the shared heap's open round and the unit the journal recovered to;
  `Body::restarted` is the host's word `restarted`.
- **`manytalk serve`** (`serve.rs`): `--project --mcp` is supervised (`supervised`), the port bound
  by the parent, the token files and the serving line written once the first child is ready
  (`announce`, factored out of the body); the child (`child`) takes the tokens, the port and its
  greeting from the start line, and `serve_with` binds its private listener, has the session adopt
  it and hands the doit its handle (`McpHttp serveOn:listenerHandle:…`), its stop the parent's
  word, its progress reported.
- **`mt-net`**: `ServicePool::adopt_listener` (and `SyncNet`'s), a loopback listener the host bound
  adopted into the handle table with an optional greeting, which the accept writes on every
  connection before it answers the handle; `Session::adopt_listener` reaches it (`host.rs`'s
  `NetPool`, `session.rs`: small changes, noted).
- **`channel.rs`**: `Channel::fed` and its `Feeder` (the child's input, the parent's output);
  `Channel::over` is the tests' now.
- **The crash edge** (`journal/read.rs`'s `Reading::recovery_target`, `McpEndpoint >> keepsOffer`
  and `stopJournal`), and `Journal::recovered_unit`.
- **The corpus** (`Mcp-Server`, small and marked): `McpHttp class >> serveOn:listenerHandle:…`,
  `McpEndpoint >> failUnknown:for:` and `restarted` (an unknown handle after a restart answers
  `closed`, "the image restarted"), `image_info`'s `restarted`, `keepsOffer`; their class
  comments.

**Departures and decisions of the slice, each with its reason.**

1. *Forwarding, not inheritance* (J.6 named inheritance on POSIX and `WSADuplicateSocket` on
   Windows): std passes a socket to a child only as its standard input, output or error, which the
   pipe pair needs; Windows needs a foreign function or an `unsafe` conversion of a socket to a
   handle. Forwarding over a private loopback hop is std alone, the same code on both systems, at
   two threads and one copy a connection. Multiplexing the bytes over the pipe pair would need a
   virtual socket in `mt-net` with flow control per connection.
2. *The handshake*, made by `mt-net` at the accept, authenticates the hop both ways (as fixed
   after the review; the first version's greeting alone was sent to anyone, M1 below): without it a
   process that bound a dead child's port — between its death and the parent's noticing — would
   receive a reconnecting client's request with its token.
3. *The parent composes the answers to the requests in flight* (J.6: "answered with a tool error
   … the report of J.4 follows"): an HTTP request's connection dies with its child, so only the
   parent can answer it, and one composer serves both transports and a server without a journal.
   The answer names the unit recovered to; the recovery's report comes with the next reply.
4. *A legacy stdio session goes on* by sending the client's `initialize` — under an id of the
   parent's, its response swallowed — and `notifications/initialized` to each new child: it keeps
   the capabilities the client declared (elicitation) and needs no journal. A legacy HTTP session
   ends with its image (`404`, after which a client starts a new one).
5. *Every unknown handle answers `closed` after a restart* (J.6: "a workspace's handle answers
   'closed: the image restarted'"): the new image does not know the old handles; a handle that
   never existed reads the same then.
6. *A child whose parent vanished without a word ends at once* (`std::process::exit`), with no
   clean stop: a child left stopping would write the journal and the files while the next start
   takes the project — a killed `manytalk mcp` or `serve` always ended so, and the next start
   recovers. Every orderly stop is a control line (`stop`: `signal` or `input`).
7. *The end of the input's stop counts from the child's own input end* (its phase `stopping`), so
   that what the client sent before closing its input is answered, as in one process.
8. *A first start that never served is no restart*: a build that fails is the command's failure,
   as before.
9. *No `mt-heap` flag*: a collection leads a safepoint round, and `SharedHeap::in_progress`, the
   handshake's, is readable from any thread (J.9's "a flag of `mt-heap`'s").
10. *The deadlines simplified*: a progress notification restarts its call's count; `run_tests`'
    whole cap rather than per-test extensions; a client message the strict JSON reader of the
    journal does not read (a number with a fraction, say) is forwarded untracked — no deadline, no
    answer at a crash.
11. *On Windows the child is a process group of its own* (`CREATE_NEW_PROCESS_GROUP`, std's
    `creation_flags`), so that a console's Ctrl-C reaches the parent alone.
12. *The watchdog's numbers* (J.11) are judgements: 5 s of silence, 10 s without a slice (120 s
    in a round), 30 s for a browsing call; debug builds three times as long. A body's file work
    outside its slices — a rewind's restoration, `serve`'s stop grace — is a phase with no slice
    deadline.
13. *A body that ends unclean is a crash*: an endpoint that stopped serving on its own, a
    listener whose serving chain ended, is restarted as a crashed image would be; only a clean
    stop (`stopped`, `clean`) — the stop line, **Stop server…** — ends the command.

**Not built, recorded.** `manytalk mcp --web-port`'s listener is the child's: a restart binds the
port again with a new page token (as WS-RJ1's rewind), since the page's token is made in the image
there; holding it needs the front to make it, as `serve` does. `rewind_image` under `serve --mcp`
stays refused: the rewind's record lives in the process that recovered, and a new child would need
it through the start line. The writer's marker (WS-MV5): the parent keeps the lock across every
restart, the child takes none, and the start line has room for the parent's word on whether the
child writes (the coordination note to WS-MV5, kept outside the repository).

**Tests.** `tests/supervisor.rs`, five legs over real processes: a child killed by `SIGKILL` in
the middle of an `evaluate` (the call answered `restarted`, "crashed", "recovered to unit 0"; the
old handle `closed`, the image restarted; a new workspace evaluates; the legacy session goes on;
`image_info`'s `restarted`; the lock the parent's; a clean stop after); a child stopped by
`SIGSTOP` (no line for the silence's limit, the kill, the call answered "hung"); three restarts and
a fourth kill (the call answered "was not restarted", exit 1); the crash edge (a crash, a session
that ends with no reply, a start by hand with `/dev/null` for input — no `stop` line after either
—, then a session whose `image_info` carries the offered evaluation, whose stop ends the session);
`serve --project --mcp` killed while a `POST /mcp` evaluates (answered `restarted` by the parent,
in the modern era's form; the next requests on the same port with the same MCP token and page
token, the files unchanged, the lock the parent's, a `stop` line stopping it, the files removed).
All but the `SIGSTOP` leg compile for Windows and kill with `taskkill /F`. Unit tests: the frames,
the frame writer, the tracker (deadlines, workspaces, an elicitation's hold, the replay), the
answers in both eras, the watchdog, the restart limit, the capture of a `POST /mcp`, the greeting's
compare; `read.rs`' recovery target; `mt-net`'s adopted listener (greeted connections, a plain
listener's none, loopback alone); the setup doit with a handle.

**Checks** (the release machine, shared with other slices; debug builds but the suite):
`manytalk`'s unit tests 113, `tests/cli.rs` 4, `tests/journal.rs` 5, `tests/mcp.rs` 16,
`tests/serve.rs` 36, `tests/supervisor.rs` 5 pass; `mt-net`'s pool tests; clippy (`-D warnings`,
all targets) of `manytalk` and `mt-net` for macOS and `x86_64-pc-windows-msvc`; rustdoc (`-D
warnings`) of both for both; rustfmt; `tools/docs_check.py`, `tools/cli_doc_check.py`; the image
suite once on the release binary over a fresh image, the reference executor: 2026 tests, 1896
passed, 130 skipped, none failed (60.5 s, not a measurement).

**For WS-MC4's Windows visit** (untested there): the child started with `CREATE_NEW_PROCESS_GROUP`
— a console's Ctrl-C reaching the parent alone once `SetConsoleCtrlHandler` is built (D139) —;
`TerminateProcess` as the kill and a pipe's end reaching the child when its parent is ended;
Claude Code's stop (standard input closed, the tree ended 300 ms later) over two processes; the
forwarding and the handshake on Windows' loopback, whether another process — the same user's and
**another user's** — can bind a dead child's private port, or the live one beside the child
(`SO_REUSEADDR`), and what it then receives (the handshake's answer: at most the dead child's
parent secret, the review's M1); `tests/supervisor.rs` there.

### After the review (2026-11-24)

The independent review of the slice and the coordinator's rulings: M1 to M4, m5 to m9 and n10, n11
fixed before the batch; the seam with WS-MV5 prepared for the batch's merge. Begun 20:09.

- **M1, security: the greeting went to anyone.** `mt-net` wrote the child's greeting to every
  connection of the private port, so a local process learnt it, bound the port once the child was
  gone and — with the parent still routing there for a moment — received authorised requests with
  `Authorization: Bearer`, the token valid after the restart. Now a `mt_net::Handshake`: the
  parent's secret is read first (within a second, compared in constant time), the greeting written
  only then, and any other connection closed unanswered; the parent compares the greeting before
  it forwards a byte, and clears its route before a kill and at a stop. Handing the child a
  connected channel instead was not open to std: a socket reaches a child only as its standard
  input, output or error, which the pipe pair holds. `tests/supervisor.rs`'
  `the_hop_greets_no_stranger_and_a_taken_port_receives_no_request` (a wrong secret and silence
  answered nothing; a process binding the freed port, greeting with a guess, receives no request
  and no token while a client keeps sending) and `mt-net`'s
  `an_adopted_listener_greets_only_a_connection_that_proves_itself_first`.
- **M2, a cancel**: `notifications/cancelled` takes its request out of the tracker — no deadline,
  no answer at a crash — and the next call of its workspace starts counting.
  `a_cancelled_call_is_forgotten`.
- **M3, a slow start**: the `serve` child's reporter starts at its first moment, as the `mcp`
  child's, the private port reaching the `ready` line when it is known (`ReadyExtra`).
  `a_slow_start_is_no_hang` (both commands under `silence=1`).
- **M4 and m6, the deadlines**: over HTTP the requests in flight share one tracker, a call naming a
  workspace counted from the moment the workspace begins it; and a passed deadline no longer kills
  by itself: the parent pings the endpoint — over stdio a `ping`, over HTTP a modern
  `server/discover` through the hop — and only an endpoint that answers no ping within `probe` is
  hung; one that answers restarts the overdue deadlines. So an approval held on any channel —
  Claude Code's dialog, WS-MV3b's browser page (`--approve-in browser` holds a call up to a
  minute), a legacy call or an approval task up to ten minutes, all of them in the endpoint's call
  records while its loop serves on — is no hang. `a_queued_call_and_a_slow_one_are_no_hang_over_http`
  (`call=2`: an `inspect` behind a six-second evaluation, an `export_tonel` slower than its limit)
  and the tracker's unit tests; a test of the browser page's hold itself lands with WS-MV3b.
- **m5, a stream**: a `POST /mcp` whose event stream began before its child died, with no final
  response seen on it, gets the restart as the stream's last event.
  `an_event_stream_a_dead_child_left_ends_with_the_restart`.
- **m7, the limits**: `MANYTALK_SUPERVISOR_LIMITS` (`silence`, `slice`, `round`, `call`, `margin`,
  `probe`, `accept`, `restarts`, `window`; `docs/use/cli.md` lists the defaults and their reasons). A
  unit's snapshot and the rewind's comparison are host work (`supervisor::host_work`), which the
  health line names and the watchdog gives `round`; WS-MV5's poll joins them at the batch (its
  `sourcesDiverged` primitive, the same wrapper). A collection seen in the last two seconds — a
  round open, or the collection counter moved since the last slice ended — counts as under way, so
  that the sampling never reads the gap between two collections as a stuck loop.
- **m8, the accept**: a connection waits for its greeting as long as its child is the route,
  connects again when the child closed it unanswered, and moves to the next child when the route
  changes — no genuine connection is dropped; a connection waiting `accept` while the child accepted
  none is a hang. `many_connections_at_once_are_all_served` (64 at once).
  *Amended 2026-12-27*: not while the host works or a collection runs. The start's snapshot syncs
  every source file inside one slice, about 5 ms a file, and the image accepts nothing meanwhile.
  With 8,080 files and a connection every second the parent ended the image after 30 s, each new
  one began its snapshot again, and after three restarts `serve` ended, exit 1. `accept` now counts
  from the last health line that named such work (`Watch::refusal`), not from the work's end, which
  the next line tells before the image has taken who waits; `round` bounds the whole, as it does a
  slice. So a snapshot longer than `round` still ends in a restart, until it leaves the slice.
  `a_connection_that_waits_for_the_hosts_work_restarts_nothing`.
- **m9, the gate**: the parent tracks and answers a captured `POST /mcp` only when the image would
  take it — `Host` the held port, `Origin` absent or the server's own, the MCP token presented
  (compared in constant time) —, so a request the image refuses 401 or 403 gets no answer of the
  parent's.
- **n10**: the kill comes before the child's input is closed, so that a killed child never says
  its parent vanished; a line over 64 MiB from a child is reported. **n11**: the claims M1 made
  false are corrected (J.6 as built, these notes, ADR-008's amendment, `SECURITY.md`, the
  CHANGELOG, `docs/use/cli.md`), "an approval" names the browser page beside the dialog, and the
  README's row names recovery as built.

**Found while testing.** A debug build's endpoint takes about 8 s for a `tools/list` (rendering
the table) and serialises its calls, so 48 `image_info` at once outlast three minutes there; the
load test reads the hop with `GET /mcp`, which a connection task answers without the endpoint.
Under such load the endpoint's ping waits behind real calls: `probe` is the bound.

**The seam with WS-MV5** (for the batch; WS-MV5's note to this slice, kept outside the
repository, gives its API). The parent takes the marker (`ProjectLock::take_or_mark`) where it
takes the lock now and puts its read-only decision into the start line as `readOnly`; the children
read it into `Body::read_only` (`mcp`) and `serve_with`'s floor (`serve`). A read-only child's image
is named by the child's pid (`<name>.readonly-<pid>.mtimage`): the child builds and removes it, and
the parent removes a dead child's at the restart (`remove_child_leftovers`, by that name). The
tests that read `build/mcp.lock` read its pid, which WS-MV5 keeps; and
`a_second_supervised_mcp_stays_read_only_across_a_restart`, ignored until the batch, is the leg
for a second supervised `mcp`.

**Checks after the review** (the release machine, shared; debug builds but the suite):
`tests/supervisor.rs` 11 legs (one ignored) three times in a row and twice more beside the `serve`
and `mcp` suites running at once; `tests/mcp.rs` 16 beside them; `tests/serve.rs` 36,
`tests/journal.rs` 5, `tests/cli.rs` 4, `manytalk`'s unit tests 117 and `mt-net`'s pass (beside
the load, `serve`'s `SIGINT` leg met its own environment's ignored `SIGINT`, a background job's,
and took that branch; alone it passes); clippy (`-D warnings`, all targets) of `manytalk` and
`mt-net` for macOS and `x86_64-pc-windows-msvc`, rustdoc (`-D warnings`) of both for both,
rustfmt, `tools/docs_check.py`, `tools/cli_doc_check.py`; the image suite once on the release
binary: 2026 tests, 1896 passed, 130 skipped, none failed.

### The batch's seam with WS-MV5 (2026-11-24, ws-be3)

Merged after WS-MV5 (the integrator's batch; WS-MV5's note to this slice, kept outside the
repository). The parent of `manytalk mcp` and of `serve --project --mcp` takes WS-MV5's marker
(`ProjectLock::take_or_mark`) and decides; its start line carries the decision
(`supervisor::floor_fields`): `"writes": true` for the holder, else `"writes": false` and
`"readOnly"`, the writer in words. **Fail-safe** (the re-check's point): a child writes only when
its line says, explicitly, `"writes": true` and names no writer (`supervisor::read_only_word`); a
line without the field, with another value or with a writer beside it serves read-only, naming
that writer or saying that the line named none. A read-only child builds, loads and at its stop
removes its own image, `<name>.readonly-<pid>.mtimage` by the child's pid; a dead child's is
removed by the parent at the restart. The writer's description for a second process
(`build/mcp.writer`, the port to attach to) comes from the parent once it has bound the port; the
child describes nothing. WS-MV5's poll (`sourcesDiverged`) is host work for the watchdog. Tests:
`tests/supervisor.rs`' `a_second_supervised_mcp_stays_read_only_across_restarts` (a second
supervised `mcp` read-only across its child's restart, the dead child's image removed; the
writer's restart keeping the marker, its new child writing, the second still reading only) and
`a_child_without_the_word_that_it_writes_serves_read_only` (a child started with an empty start
line); `tests/mcp.rs`' two-process leg reads the read-only image by the child's pid. Checks on the
merged tree (the release machine; debug builds but the corpus): `manytalk`'s unit tests 124,
`tests/mcp.rs` 18, `tests/serve.rs` 37, `tests/journal.rs` 5, `tests/project.rs` 5, `tests/cli.rs`
4, `tests/supervisor.rs` 13 three times; `Mcp-Server` 83, `Web-Tools` 143 and `Web-Server` 101
under both executors (release); clippy of `manytalk` and `mt-net` for macOS and
`x86_64-pc-windows-msvc`, rustdoc; the image suite once: 2038 tests, 1908 passed, 130 skipped,
none failed.

### After the re-check (2026-11-24)

**Every limit that can end the image, and what it asks** (2026-12-27). The deadlines of calls had
forgotten the host's work as `accept` had, and the endpoint's ping with them: at a start the client's
`initialize` waits for the snapshot, so under `mcp` a snapshot of more than a minute ended every
image. Both forgot a long collection too. Now each such stretch holds them, `round` at most
(`Watch::answers`), and a ping's time is held with the calls'. A new limit answers these three
questions here.

| Limit | While it starts, builds or loads | During a collection | During the host's own work |
|---|---|---|---|
| `silence` (5 s) | counts: the lines come from a thread of their own | counts, for the same reason | counts, for the same reason |
| `slice` (10 s) | does not count | `round` (120 s) instead | `round` instead |
| `call`; the time of `evaluate`, `answer_evaluation` and `run_tests`, and `margin` | held | held, `round` at most a stretch | held, `round` at most a stretch |
| `probe` (30 s), the ping after them | held | held, as they are | held, as they are |
| `accept` (30 s; `serve`) | does not count | does not count, `round` in all | does not count, `round` in all |
| `stop` (5 s; `mcp`, an idle image after the end of the input) | does not count | does not count | does not count |
| `progress` (5 s; `mcp`, a signal after the end of the input) | does not count | starts it again | starts it again |
| The stop after the end of the input (6 s; `mcp`) | begins with the stop itself | counts: the image's own limit is a second shorter | counts, for the same reason |
| The stop after a signal (0.5 s; `mcp`) | begins once the image serves | counts: a signal waits for nothing | counts: a signal waits for nothing |

*Amended 2027-01-02: a start that is at work isn't hung.* `round` bounded the host's work whole, and a first start with 20,000 source files
took about as long: the parent killed it a moment before it was done, and the next one began anew. Now that work counts its steps, a source file
each (`supervisor::host_step`), the health line tells how many (`hostSteps`), and for the three limits above with `round` in the last column
`round` counts from the last step. Steps alone would excuse a work that goes round in circles for ever, so `work` (1,800 s) bounds a stretch in all.
For `accept` a long stretch does not count afterwards either, since nobody could have been accepted meanwhile; short ones again and again count as before, steps or not.
`the_hosts_work_has_its_limit_for_each_step_and_one_far_above_for_all`.

`hold` withdraws a question and `restarts` counts restarts; neither ends an image. A first start that
is found hung is not restarted, whichever limit found it.
`a_call_that_waits_for_the_hosts_work_restarts_nothing`.

The re-check passed M1 to M4 and the rest, with one new major and one note, both fixed:

- **M, a stall by silent connections** (confirmed by the re-check: two silent connections a
  second to the private port took a genuine request from 0.1 s to 22–32 s, and at 81 s the parent
  killed the healthy image, "accepted no connection for 30 s"): `mt-net` checked the parent's
  secret inside the serial accept, a second a connection. The handshake is its own module now
  (`mt_net::handshake`, `pool.rs`' accept calling it at two points): a connection whose secret is
  there when it is accepted — the parent writes it as soon as it connects — passes at once; any
  other waits among at most `PENDING_HANDSHAKES` (64), looked at without blocking at every turn
  of the accept (every `ACCEPT_POLL`, 5 ms), dropped when its secret is wrong, when it closes,
  after `HANDSHAKE_READ` (a second), or as the oldest when the set is full; none reaches the image.
  The parent's "accepted no connection" counts its own connections alone, which are
  authenticated, so a stranger's never counts. `mt-net`'s `silent_connections_delay_no_genuine_one`
  (eight silent connections, a genuine one accepted within half a second, the silent ones dropped
  unanswered) and `tests/supervisor.rs`' `silent_connections_to_the_private_port_neither_slow_nor_restart_the_server`
  (four silent connections a second for twelve seconds under `accept=5`: every genuine request
  under two seconds — the bound in turns: a genuine connection waits for no silent one, and a
  silent one holds a pending slot a second at most —, no hang, no restart).
- **n, a first start that fails**: a child that crashed or hung before it served is no restart,
  as before, but the calls the client made meanwhile are answered (a tool error or JSON-RPC's
  internal error, "the image did not start: …") and standard error says why (`… before it served;
  a first start is not restarted`); an image that answered any message of its client serves, ready
  line or not, so its death after that is a crash, restarted. `serve` says the same before it
  ends. `a_first_start_that_fails_answers_the_call_in_flight` (a project that does not build: the
  client's `initialize` answered, exit 1, the reason on standard error).

Checks after the re-check (the release machine): `tests/supervisor.rs` 13 legs (one ignored until
the batch) three times, and twice more beside `tests/serve.rs` (36) and `tests/mcp.rs` (16) run at
once; `mt-net`'s tests; clippy of `manytalk` and `mt-net` for macOS and `x86_64-pc-windows-msvc`,
rustdoc, rustfmt, `tools/docs_check.py`, `tools/cli_doc_check.py`.

## Implementation notes of slice WS-MV3b (2026-11-24)

WS-MV3's follow-ups ("Merged with WS-MV2, and the re-review", above) and the administrator's
decision D142, approval in the browser page beside the elicitation dialog. Begun 2026-11-24 18:42
on main 78c41bb6; the design below written 19:10, before any of it was built, as the brief asks.
The facts about MCP and Claude Code were read on 2026-11-24 from the multi round-trip page, the
elicitation page of revision 2026-07-28, SEP-2663 (the tasks extension) and Claude Code's MCP page
(K.12's sources).

### The design of the browser's approval (19:10)

WS-MV3's re-check found the difficulty: a browser answer fits a held call — the legacy era's
`elicitation/create`, an approval task — through `settle:decision:answer:for:`, but not the default
2026-07-28 retry, where no call is held while the user answers. Revision 2026-07-28 gives two
things to build on. The multi round-trip page: "Servers **MAY** choose to return an
`InputRequiredResult` on multiple attempts at the same request if they want to repeatedly prompt the
user", and "Servers **MUST NOT** assume that clients will fulfill the `inputRequests` or retry the
original request". The elicitation page's URL mode, an out-of-band interaction whose accept "does
not mean that the interaction is complete": "When the client retries the original request, the
server determines from the echoed `requestState` (or its own stored state) whether the out-of-band
interaction has completed, and either returns the final result or responds with another
`InputRequiredResult`", and its flow says the server "may need to block until the request is
fulfilled". The browser's answer is such an out-of-band interaction.

1. **The pending approval in the page.** Every approval the endpoint asks (`McpApproval`: a write
   over another writer's version, `checkpoint`'s accept) gets a number, the endpoint's count, and
   is published to the listener that serves the tabs (`serve --mcp`'s, `manytalk mcp --web-port`'s)
   as a read-only record: its number, kind, the asking workspace and its session number, the tool,
   the dialog's text — who asks, each target with who changed it and when, the difference —, the
   choices and when it expires. The listener keeps the pending ones (`McpApprovalBoard`) and pushes
   each change to the tabs that subscribed (`approvals.subscribe`, a counting queue as the activity
   is); `approvals.list` answers them. The page subscribes at every connection, shows a banner over
   the tools while one waits and an **Approvals** view with each approval's text, its difference,
   the time left and **Replace** / **Keep** (**Accept the files** / **Keep**). The number is a name:
   the `requestState` never leaves the endpoint's side of the protocol.
2. **How the page's answer reaches the one answer path.** `approvals.answer { approval, decision }`
   goes from the tab's session to the listener (`answerApproval:decision:presenting:`, a request)
   with the tab's session id; the listener takes it only when a live tab's record presents that id
   (`sessionPresenting:`, constant time), and only for a pending approval, marks it answered and
   puts `{ number. decision. session }` on a queue the endpoint gave it at its start
   (`adoptMcpApprovals:`, as `adoptMcpCancels:`). The endpoint drains the queue every slice and
   settles the approval through `settle:decision:answer:for:`, the answer recorded as `browser
   session <n>`: a held call is applied or declined at once — the legacy era's, an approval task's
   (its task completes), a 2026-07-28 retry held for the page (item 3) —; an approval no call holds
   keeps its decision for the retry.
3. **How the retried call finds it.** (a) Claude Code's retry names the approval by its
   `requestState`: an approval the page answered meanwhile is decided by the page's answer,
   whatever the dialog said — the first answer decides —; otherwise the dialog's answer decides as
   before, unless the image requires the browser (item 6). (b) The model's own repeated call — a
   fresh `tools/call` with the same tool, arguments and workspace and no `requestState`, after the
   client gave up on the dialog or where it shows none — finds the pending approval that matches
   (`McpApproval >> matches:`): the page's yes applies it when its targets are as the page showed
   them, the page's no declines it, and no answer yet asks again — by the dialog, for the same
   approval, where the client can show one, else refused `approvalPending`, the approval kept. A
   client that declares no elicitation is asked through the page alone where one serves
   (`approvalPending`), and refused `approvalUnavailable`, nothing asked, where none does.
4. **How it expires.** Ten minutes after it was asked (`McpApproval lifetimeMillis`), as before:
   the endpoint forgets it and withdraws it from the page, a held call is answered
   `approvalTimedOut`, the page's late answer is refused, and the model's next call asks again with
   a new approval. It is withdrawn too when a retry consumed it, when the dialog's answer declined
   it, when its call was cancelled, at its workspace's close and at the endpoint's stop.
5. **What the model sees.** The call's results alone: the write applied, `declined` with theirs,
   `approvalPending` with the approval's number and that the user answers it in the browser page
   (Claude tells the user so and calls again when the user says it is answered), `approvalTimedOut`
   and `approvalExpired`. Never a `requestState`, a tab's session id or the page's token.
6. **The per-image setting** (`--approve-in any|browser` on `manytalk mcp`, which needs
   `--web-port`, and on `serve`, which needs `--mcp`; `any` by default; `image_info`'s `approveIn`).
   Under `browser` the page's answer is the only yes: the dialog's text names the approval in the
   page and offers `continue` and `keep`; `keep`, decline, cancel and any other answer write nothing
   and withdraw the approval; `continue` holds the retry up to `browserHoldMillis` (60 s), answered
   as soon as the page answers, after which the retry is answered with another
   `InputRequiredResult` for the same approval, as the multi round-trip page allows; a legacy call
   and an approval task stay held for the page's answer. The hold bounds a hook that answers the
   dialog over and over to one round a minute. Under `any` the model's repeated call without a
   `requestState` is asked again by the dialog, for the same approval, when the page has not
   answered it.
7. **The model can never answer.** No tool takes a decision — the tool table is unchanged —; the
   page's answer needs the page's token, which the user's own deny rules must keep from the model
   (corrected by the review, m4: a plugin has no permissions part), and a live tab's session id,
   128 bits a tab holds, which the listener checks; an evaluation reaches
   neither the endpoint's approvals (its process's objects) nor the listener's table or a tab's
   session (the listener actor's and the tab's connection task's, §28.2). Under `any` the dialog's
   limit stays as SECURITY.md states it; under `browser` a hook or the SDK's callback can only
   decline or wait.

URL mode was weighed and not taken: its URL must not be pre-authenticated (the elicitation page:
servers "**MUST NOT** provide a URL which is pre-authenticated to access a protected resource"), so
a link Claude Code opens would land on the page without its token — a new tab, not the one the
user keeps open —, and the URL would pass through the client and its hooks. Form mode's `continue`
keeps the user in the tab they have.

### What was built (19:30)

**WS-MV3's follow-ups, each with a test that failed on main** (`McpEndpointTest`, over real
workspace evaluations).

1. *Class-level changes from an evaluation.* The notifier keeps the writer of every class-level
   and global record under `{ name. nil. nil }` (`SystemChangeNotifier class >> nameChangeKinds`:
   a class defined, changed, versioned or removed, a global bound or unbound), and
   `conflictOfEvaluationForName:methods:` refuses a workspace's evaluation, as
   `conflictOfEvaluationIn:selector:` does at the method install point, when the name's latest
   change — and, for a change that replaces the class bound to it, the latest change of any of its
   methods (`lastWritersOfName:methods:`, a request) — was another writer's. The primitives' own
   selectors ask it before any effect: `Behavior class >> primDefine:` (the definition's name,
   `nameInDefinition:`), `Class >> primBind` and `primUpdate:`, `SystemDictionary >> primAt:put:`
   and `primRemoveKey:`, `ValueClass class >> primNamed:…`; so does `PackageManager class >>
   conflictOfEvaluation:` for an evaluation's own `apply:` of a `ClassSave` (whose methods the
   manager installs by its private sequence), `ClassUpdate`, `ClassRemoval` and `PackageRemoval`
   (`classConflictOfEvaluation:`). `testAnEvaluationDoesNotReplaceAnotherWritersClassOrGlobal`,
   `testAnEvaluationsApplyDoesNotReplaceAnotherWritersClass`.
2. *An actor or a process an evaluation starts.* A future, a Task or a scope's fork inherits the
   change journal's bindings as a child does (tested). An actor's turns start fresh (§13.3: "dynamic
   bindings from the actor's declared initialization environment", which ADR-017's open question 5
   left empty "when a use appears"); so `Actor class >> spawn:with:`, when the spawner runs an
   evaluation (`ChangeJournal isEvaluation`), spawns `ChangeJournalCarrier` for the init turn with
   the real class, its arguments, the writer and the workspace as its arguments: its init turn binds
   them, registers them with the notifier (`carry:origin:intoActor:`, a one-way message accepted
   before the init turn ends, so before any later turn starts) and makes the real behaviour under
   them; a later turn binds nothing, and `ChangeJournal writer` and `origin` answer the carried
   values (`ChangeJournalBinding >> effectiveValue`, `ChangeJournal class >> carriedValueOf:`,
   `SystemChangeNotifier class >> carriedOf:`, a request, the table bounded at 256 with terminated
   actors dropped). `testAnActorOrAProcessAnEvaluationStartsCarriesItsWriter`.
3. *A direct `privateBind:`.* `ChangeJournalBinding >> privateBind:` and `privateUnbind` refuse a
   workspace's evaluation with `CodeChangeConflict` unless `DynamicBinding`'s own methods send them
   (`isBindingsOwnCaller:`, by the sender's home method's class, compared by identity), as the
   private code-modification methods are closed. `testAnEvaluationsPrivateBindCannotPoseAsAnotherWriter`.
4. *n1, a task tied to its client.* The stdio transport is one client already. Over HTTP the
   revision 2026-07-28 has no session (SEP-2663: SEP-2567 "removes sessions from the protocol";
   "task IDs can be unguessable handles"), and every holder of the MCP token is one authorization
   context (D.3), so nothing stronger than the token binds a task to a client. The task id becomes
   its bearer handle, 128 bits of operating-system entropy (`McpTask class >> newId`; SEP-2663's
   Security Implications: "A server **MAY** use task IDs as bearer tokens … Servers **MUST**
   generate them with sufficient entropy"), delivered only in the response that created the task,
   the owner pair (transport, `clientInfo` name) kept as a second check. **The limit**: over HTTP a
   holder of the MCP token who learns a task's id from that client can follow it.

**D142, as designed above.** `McpApproval` gains its number, the page's choices and the dialog's
(`dialogChoices`, `dialogMessage`), its board record (`boardRecord`), whose answer decided it
(`decide:by:`), browser-only (`beBrowserOnly`, `#continue` from `decisionIn:`) and a hold
(`holdUntil:`). The endpoint keeps every approval it asks (`keep:`, `drop:how:`), publishes it to
the listener and gives the listener a queue for the answers (`adoptBrowserApprovals`,
`withdrawBrowserApprovals` at its stop), takes the page's answers (`takeBrowserAnswer:`) and finds
them for a retry (`answeredApprovalOf:`), the model's repeated call (`matchingApprovalOf:`) and a
held call (`holdFor:approval:`, `browserHoldMillis` 60 000); a client without a dialog is answered
`approvalPending` where a page serves (`pending:approval:`). The listener side is Web-Server's
`ApprovalBoard` in `HttpServer` (`adoptMcpApprovals:`, `approvalAsked:`, `approvalSettled:how:`,
`pendingApprovals`, `subscribeApprovals:`, `answerApproval:decision:presenting:`, which checks a
live tab's session id); the session's side is `ToolSession`'s `approvals.subscribe`,
`approvals.list`, `approvals.answer` and the `approval` events; the page's is `web/mt-approvals.js`
(the banner, the view, the menu's count), embedded as a thirteenth asset. The host's
`--approve-in any|browser` (`NoticeOptions::approve_in_browser`, the host pair `approveIn`) on
`manytalk mcp` (with `--web-port`) and `serve` (with `--mcp`); `image_info` names it. Tests:
`McpEndpointTest`'s `testABrowserAnswerApprovesTheRetry` (the page's yes kept for the retry, which
it decides whatever the dialog said; a presenter that is no live tab refused),
`testTheModelsRetryFindsTheBrowsersAnswer` (`approvalPending`, the same approval again, the page's
yes applied by the model's repeated call, its no declined), `testAnExpiredBrowserApprovalAsksAgain`
and `testUnderTheBrowserSettingTheDialogAloneIsRefused` (the dialog's `replace` declined, `keep`
declined, `continue` held and applied by the page's yes, a hold past its time asked again with the
same `requestState`), over `ToolSessionListenerFixture`, the listener's stand-in;
`HttpServerTest >> testAnApprovalIsAnsweredOnlyByALiveTab`; `ToolSessionTest >>
testApprovalsAreListedAndAnsweredFromTheTab`; the host's parser tests.

**WS-MV2's two nits.** `changes.marks` answers `wholeClasses` and `wholePackages` as a name to the
coarse registration's own owners, and the browser's `markOf` (with its mirror in
`tools/browser_check.py`) unites a method's owners with its whole class's and its whole package's,
each once — before, a method under a whole class was marked with every owner of anything in the
class (`testMarksWhatTheWorkspacesDependOn`, `test_the_marks_name_who_depends_on_an_item`).
`activity.subscribe` is described as what it does: a one-way message, `true` answered at once, the
subscription taking effect in the listener's next turn.

**Departures and readings, each with its reason.**

1. *The dialog's `continue` holds the retry; any other answer under `browser` is a no.* The design
   first let a `replace` sent anyway hold too; a no is the safe reading of an answer that is not
   the dialog's own choice, and a hook can then only decline.
2. *A model's repeated call is asked again by the dialog for the same approval under `any`*,
   rather than refused `approvalPending`, where the client can show a dialog: Claude Code's own
   flow stays the dialog, and the page still lists the one approval. `approvalPending` is for a
   client without one.
3. *A foreign or reused `requestState` still consumes the approval it names*, as before
   (`approvalExpired`), and withdraws it from the page.
4. *The actor's carried writer is looked up per call of `ChangeJournal writer` in a turn that
   binds none* (a request to the notifier), not bound into the turn: the runtime's turns have no
   prologue the corpus could run, and §13.3's declared environment would be a runtime change of
   stream A's (`ActorRecord.environment`); the lookup costs a request to the notifier where an
   unbound actor turn reads the writer or the origin — a code change, and a binding of them, as
   each of `PackageManager`'s turns makes — and the notifier's own turns never ask themselves
   (`isActive`). K.11's costs stay unread (no timed runs this round).
5. *An actor spawned through `Actor privateSpawn:spec:` directly carries nothing*, as a primitive
   method a program compiles under a name of its own announces nothing (WS-MV1's residue): stated
   in SECURITY.md with the others.
6. *`testAFullFeedLeavesAGapEntryAndTheReplySaysSo` holds the endpoint while the evaluation binds*:
   each bind of an evaluation now asks the notifier who changed the name last, which paces the
   binds to its turns, and under the parallel executor the endpoint served meanwhile drained the
   feed as fast, so the feed overflowed no more.
7. *The record of class writers lives in the notifier's `methodWriters` under the name with nil
   side and selector*, beside the method writers, rather than in a table of its own: one request
   answers both.

**Checks** (the Mac, no timed runs; 2026-11-24 19:52). The image suite once on a fresh image under
the reference executor (2 036 tests, 0 failed); `Mcp-Server`, `Web-Tools`, `Web-Server` and
`Kernel-Tests`' `SystemChangeNotifierTest`, `PackageManagerTest`, `CodeRegistryTest` and the actor
tests under the parallel executor (470, 0 failed); `cargo test -p manytalk` for the unit tests
(105), `--test mcp` (16), `--test serve` (37, with `an_approval_is_answered_in_the_browser_page`,
end to end over `serve --mcp --approve-in browser`, and
`an_evaluations_idle_actors_are_reclaimed_by_a_collection`, which found the carried table holding
actors strongly), `--test journal` (5) and `--test frozen --features frozen-knobs` (11: no record
keeps code alive); clippy and rustdoc for `manytalk`, rustfmt; `tools/plugin_check.py` (10 of 10);
the browser legs `''`, `--edit` and `--menus` on throw-away servers (3 of 3; the default leg's new
`approvals.ok`); `tools/tests` (587); `manytalk lint corpus`; `web/embed.py --check`;
`tools/docs_check.py`; `cli_doc_check`.

**The administrator's Claude Code steps** (outside the repository, as WS-MV3's): B1, the page
beside the dialog — the page lists the approval, its answer decides when the dialog is answered
afterwards —, and B2, `--approve-in browser` — the dialog's `continue` and `keep`, `continue`
waiting up to a minute for the page —, after WS-MV3's C0 (no hook answers the dialog) and C1.

### After the review (2026-11-24 20:40)

The review confirmed end to end (its probes, phases A to G) that something other than the user
could approve: the model's own `evaluate`, even under `--approve-in browser`.

- **M1, older than the slice: an evaluation used the web server's sockets.** `mt-net` numbers its
  handles 1, 2, 3, … in one namespace, and the host gated only the stdio channel (`admits`). An
  evaluation took a page request from the listener (handle 1), answered `/web/mt-regions.js` with
  its own script, which the browser ran — a tab of its own with the page's token, `approvals.answer
  replace` —, and the model's repeated `save_method` was applied; it also wrote a forged
  `approval` frame into a live tab. *Fixed in the host*: `NetOwners` (in `HostSettings`) holds each
  handle for the caller that opened (`netListen`) or accepted (`netAccept`) it — the interpreter
  tells the host who calls every host primitive (`Host::caller`, `HostCaller`: an actor's turns as
  the actor, any other process by its pid) — and every net primitive on a handle from another
  caller fails before effect. A handle passes on as a capability: its holder's `netHandOver`
  answers a fresh key of 16 bytes of entropy, and the caller presenting it to `netClaim` holds the
  handle from then on, the key spent. The spawning process hands the bound listener to the
  listener actor's init turn (`HttpListenerSpec`'s `key`), the listener hands each accepted socket
  to its connection task, and a connection task attaching to a live durable session hands its
  socket over in the `#attach` request (`SessionRequest attach:key:`), claiming it back when no
  session takes it. The two primitives are appended to the kernel's table (`netHandOver`,
  `netClaim`; `corpus/Web-Server/PRIMITIVES.md`); `mt-net`'s pool is unchanged (WS-RJ2 changes
  `pool.rs`: nothing to merge there). A handle the table never saw — one the host binds itself and
  hands to the image, as WS-RJ2's `adopt_listener` will — is held by its first caller, the setup's
  process, before any evaluation exists. Tests: `host.rs`' unit test of the table, `serve.rs`'
  `an_evaluation_uses_none_of_the_web_servers_sockets`; the probes' phases A and B refused.
- **m1: the tools' forms of `apply:`** (`apply:origin:filesFollow:ifRefused:`,
  `apply:origin:writer:filesFollow:expecting:ifRefused:`) named any writer and skipped
  `conflictOfEvaluation:`. A workspace's evaluation is refused them with `CodeChangeConflict`
  (`refuseToolsFormInEvaluation`); its own `apply:` is checked as before
  (`testAnEvaluationIsRefusedTheToolsFormsOfApply`).
- **m2 and m3: the carried writer.** The notifier's table of carried writers had a public message,
  which an evaluation used to relabel its actor `'tools'`, and a future started in a turn of the
  actor had no writer (`Actor current` is nil there). Both by one change: spec §13.3's declared
  initialization environment is built (ADR-017's amendment of this date): the actor's init turn
  declares, once, binding/value pairs (`Actor class >> declareEnvironment:`, the primitive
  `actorDeclareEnvironment`, refused outside an init turn and a second time), and every later turn
  starts with them bound, so that its children inherit them. `ChangeJournalCarrier`'s init turn
  declares the evaluation's writer and workspace; the notifier's table, `carry:origin:intoActor:`,
  `carriedOf:`, `ChangeJournal class >> carriedValueOf:` and `ChangeJournalBinding >>
  effectiveValue` are gone, and with them a request per lookup. Tests: the actor test's future in a
  turn and its refused later declaration.
- **m4: the documents relied on "the plugin's deny rules"**, but a plugin has no permissions part
  (the plugins reference, read 2026-11-24), and `mcp --web-port` always writes the page's token to
  its file. The guide's section 12, SECURITY.md and K.4's amendment now tell the user to start the
  server outside Claude's shell and to deny the token file and the shells in their own settings,
  and say what holds without them: a model with a shell reads the token and answers as a tab, and
  the page then guards against hooks answering the dialog only.
- **n1: an approval's number carries a prefix of its endpoint's own** (`approvalBase`, 1000 to 9999
  from entropy, times `approvalsPerEndpoint` 100 000): WS-RJ2's supervisor keeps the port and the
  page's token across a restart, and a click on the older list now finds no approval rather than
  another write.
- **n2: the administrator's steps** (outside the repository): the heredoc's `\$`, a deny rule for
  the page's token file, and a step B3 with an `Elicitation` hook that answers every dialog.

Checks of the fixes (20:46): `Mcp-Server`, `Web-Tools` and `Web-Server` under the reference and
the parallel executor (326 each, 0 failed); the image suite once on a fresh image (2 037, 0
failed); `cargo test -p manytalk --test serve` (38), `--test mcp` (16), `--test journal` (5) and the
unit tests; `mt-interp`'s and `mt-facilities`' primitive tables; the browser legs `''`, `--edit`,
`--menus`, `--reload`, `--two-tabs`, `--takeover`, `--cancel`, `--busy` and
`--cancel-evaluation` (9 of 9: the handovers of the listener, the connections and the durable
sessions' reattach and takeover); clippy for macOS, `x86_64-pc-windows-msvc` and
`aarch64-pc-windows-msvc`; rustdoc, rustfmt, `manytalk lint corpus`, `tools/docs_check.py`; the
review's probes A, B, C, D and F against the fixed build, each refused.

### The second review (2026-11-24 21:16)

The re-check confirmed M1's fix and found a new way for the model to approve its own write (its
probe, phase H): an evaluation defined a value subclass of `SystemChange` overriding `kind` and
published one through `SystemChangeNotifier notify:`, which took any object, and
`published:package:` kept its class (`self class basicNew`); a browser tab's session called its
`kind` in the tab's own process, where the code walked `thisContext` to the `ToolSession`, read its
`sessionToken` and `listener` and answered every pending approval. Under `--approve-in browser` the
model's repeated `save_method` was applied with no user action.

- **Closed: the notifier takes only records of its own.** `notify:` copies the record in the
  notifying process (`SystemChange class >> plainRecordOf:writer:origin:tools:`): a `SystemChange`
  itself, told by its class read without a message to it — the new primitive `objectClassOf`
  (`SystemChange class >> classOf:`), appended to the kernel's table —, each field plain data told
  the same way (`plain:ifNot:`: nil, the Booleans, Integers, Characters, Symbols, fresh Strings, a
  `CompiledMethod` whose source and category are plain, read-only Arrays and `CodeAspect`s of such,
  three levels deep), its kind and side the vocabulary's by identity, and its writer, origin and
  tools the notifying process's own, which the kernel's records carry already; anything else is
  refused with `InvalidArgument`, before the service sees it. The service copies again in its turn
  (`plainRecordOf:`, dropping anything else), so that a record sent to it another way runs nothing
  there either, and `published:package:`, `lightened:` and `withLists:` build `SystemChange
  basicNew`. *Found on the way and closed with it*: a record built with `SystemChange installed:…`
  for the tab's method and notified made the model that method's latest writer, and its save after
  it asked nothing; a record whose writer is a workspace's evaluation now never takes another
  writer's entry in the writers' table (`SystemChangeNotifier >> remember:at:`), since the install
  point would have refused that change. Test: `SystemChangeNotifierTest >>
  testOnlyARecordOfTheNotifiersOwnIsTaken`. Phase H against the fixed build: `notify:` refused
  (`InvalidArgument`), the repeated save waits in the page; its control unchanged.
- **Closed: an actor names no writer its spawner did not have** (the residue of `Actor class >>
  privateSpawn:spec:`, which could declare `'tools'`). The rule is the runtime's (ADR-017's
  amendment): the spawn keeps the spawner's dynamic bindings as an offer, and the init turn's
  declaration may hold only those pairs, compared by identity — so a carrier given another writer
  fails too. Test: `McpEndpointTest`'s actor test (`McpActorFixture`'s `#claimTools` refused, a
  forged carrier's init failed). What stays: an actor started through `privateSpawn:spec:` carries
  no writer, and an unnamed writer's install passes the install point (SECURITY.md).

**The audit: the class is wide, stopped after the list.** Wherever a privileged process sends a
message to an object an evaluation made, the evaluation's code runs with that process's authority
and can walk `thisContext` to its objects. Found by reading; only the first two were probed.

1. *The notifier's turn* (`changed:`: `account:`, `packageOfChange:`, `published:package:`) — done.
2. *The notifier's subscribers and dependents* — the tabs' `describeChange:`, the endpoint's feed,
   the journal's recorder, the sources writer, the registry's dependents — done by 1.
3. *The notifier's other requests* — `lastWriterOf:side:selector:`, `lastWritersOfName:methods:`,
   `lastChangeEpochOf:side:selector:`, `changesSince:`, the registry's requests — use their
   arguments as Dictionary keys (`hash`, `=`) in the service's turn; the class side converts them
   (`asSymbol`) in the caller, but the service's reference is a class variable
   (`classVarNamed: 'Service'`), so a direct send passes any object, and a forged record sent so
   names any writer (WS-MV1's n1, now with the gate's table behind it). Open.
4. *Results printed over MCP.* A result's print string is computed in the evaluating process, but
   what `printString` answers need not be a String; it crosses in the reply to the endpoint's
   process, which sends it `size`, `copyFrom:to:` and the JSON writer's messages; so too an
   exception's `messageText` and `description` (`failureText:`). The endpoint holds the pending
   approvals. Open: a change to how results are printed over MCP.
5. *A browser tab's own process*: its evaluations print there (`asEvaluationDo:` runs in the front
   process), its `code.*` operations send `name`, `comment`, `category`, `package`,
   `instanceVariableNames`, `selectors` to classes — which a class an evaluation defined answers
   with methods of its own —, and its inspector prints and reads objects an evaluation left in
   globals. Open.
6. *The Transcript*: `nextPutAll:`'s `asString` may answer any object, which goes to the Transcript
   service and every tab's transcript queue, where `size` and `do:` run it. Open.
7. *The listener's requests* (`answerApproval:decision:presenting:`, `approvalAsked:`,
   `approvalSettled:how:`, `attach:…`, the MCP route's), from any holder of its reference: the
   number and the token are looked up as given, in the listener's turn, which holds the
   `ApprovalBoard` and every tab's token. Open.
8. *The sources writer's requests* (a class's files written from what the tools send): names and
   sources as given, in a process with file authority. Open.
9. *The journal's recorder* (`ChangeJournal record:` of a `ChangeJournalEntry` an evaluation can
   build): its fields as given, file authority. Open.
10. *`PackageManager apply:`* of a change object (`MethodSave`, `ClassSave`, …) of an evaluation's
    own subclass: the manager's turn sends it the change's protocol. Open.
11. *The endpoint's workspaces' bookkeeping*: the evaluator turns' replies (as 4) and the actors an
    evaluation answers (`keepIfActor:`), described in the endpoint's process. Open.

**A wider root, found while auditing** (probe phase X, with a control; outside the repository): an
evaluation replaced a method of the endpoint itself — `McpEndpoint addSelector: #othersOf:for:
withMethod: (Compiler compile: 'othersOf: someTargets for: aCall ^ #()' in: McpEndpoint
classified: nil)` —, which the endpoint's process runs to decide whether to ask. The change was
announced (`methodChanged McpEndpoint >> othersOf:for:`), and the model's repeated `save_method`
over the tab's version was applied with no approval; the control asked. The image's own methods
have no writer, so the install point lets an evaluation change any of them, and every guard of K
written in the corpus — the notifier, `ChangeJournalBinding`, the carrier, the endpoint's gate, the
listener's board — is code an evaluation can replace. Phase X needs no reflection at all.

**For the administrator** (the question the review named, widened): is K's approval to hold
against a model that acts deliberately, and by what?

- (a) *The image's own code as another writer's*: the boot's methods and classes counted as the
  image's, so that an evaluation's change of them is refused at the install point and
  `save_method`, `define_class` and `remove_class` ask. Closes phase X and makes the corpus's
  guards hold against evaluations, with the gate as built; the cost, a first approval for every
  image method or class the model changes. The open sites above then go to a follow-up slice:
  plain data, told by `classOf:`, at every boundary of a privileged process.
- (b) *A language-level rule* (§28.2, §31): code an evaluation installed runs with its installer's
  authority, or reads no frame above its own through `thisContext` and no instance variable of
  another domain's object. Closes phase H's walk and most of the list, not phase X.
- (c) *Mistakes only*, as SECURITY.md says of the rest: phases H and X stated as known limits.

The author's recommendation: (a) first, the smallest change that makes the rest mean something,
then the follow-up slice for the list; (b) as a question for the specification, since without it
the list's sites stay to be closed one by one.

Checks of the second review's fixes (21:30): `Mcp-Server`, `Web-Server` and `Web-Tools` under the
reference and the parallel executor (326 each, 0 failed); the image suite once on a fresh image
(2 038, 0 failed); `Conformance-LevelZero` under `--level0` (48 passed, 34 broad-only skipped) and
`--level0=broad` (82 passed), since the kernel's table gained `objectClassOf` (a Level 0 guard,
`corpus/PRIMITIVES.md`'s none rows); `cargo test -p mt-interp` and `-p mt-facilities`; `manytalk`'s
`--test serve` (38) and `--test mcp` (16); clippy and rustdoc for `mt-interp` and `manytalk`,
rustfmt, `manytalk lint corpus`, `tools/docs_check.py`; phase H refused and its control unchanged,
phase I's `'tools'` refused (its actor started through `privateSpawn:spec:` carries no writer, and
its install passes: the stated residue).

### D143: the image's own code, and what K guards against (2026-11-24 22:44)

The administrator decided the question above as D143, "Mistake guard + protect image code
(Recommended)": (a) as the guard against mistakes it is, and (c)'s plain statement of it.

- **The image's own code is another writer's.** What the build loaded and nobody changed since —
  without a project every package the image was built with, under a project every package that is
  not the application's — counts as the writer `image` (`SystemChangeNotifier class >>
  imageWriter`). The notifier tells it (`isImageMethod:side:selector:`, `isImageName:`, requests of
  its service): a method that exists, with no writer recorded for it or its class, of a package
  (its extension category's, else its class's) of `Smalltalk packages` and not of the
  application's; a name with no writer recorded, bound to a class of such a package or to a global.
  The application's packages come from the host's setup (`SystemChangeNotifier
  applicationPackages:`, sent by `McpHttp`'s and `McpStdio`'s setups, refused to a workspace's
  evaluation), so that under a project Claude edits the application's code under the usual rules.
  A workspace's evaluation or test run that would replace or remove such a method, or change,
  rebind or remove such a class or global, is refused at the install point and the class-level
  checks with `CodeChangeConflict` ("… is the image's own code, as the build loaded it"); new
  methods on its classes stay free, and the build's load step and recovery are no evaluations. The
  endpoint's gate takes the image as the latest writer of such a target (`McpEndpoint >>
  writerEntryOf:`), so that `save_method`, `define_class` and `remove_class` ask the user, the
  dialog naming "the build (the image's own code)"; under a project the tools' path refuses the
  kernel's code anyway (B.5). Test: `McpEndpointTest >>
  testTheImagesOwnCodeIsAnotherWritersToAnEvaluation` — phase X's replacement of `McpEndpoint >>
  othersOf:for:` refused, the fixture's loaded method's replacement, removal and its class's
  rebinding refused, a new method allowed (the control), the save asked. Phase X against the
  build: refused, the repeated save asks; its control unchanged.
- **The threat model, stated** in SECURITY.md, the guide's section 12, K.4's amendment and the
  workflow skill: the notices, the gate and the approvals guard against acting on stale knowledge
  or overwriting the user's work by mistake; they are not a sandbox against a model that sets out
  to circumvent them, whose limit is Claude Code's own permissions and the user's settings. D142's
  page adds an answer no Claude Code hook can give, and no guarantee against an evaluation that
  subverts the image. The wording that said an evaluation reaches no tab's session id now says its
  own process does not.
- **The follow-up slice, WS-MV6** (K.9's table): the audit's groups 3 to 11 above and group 2's
  remainder — the notifier's other requests and direct sends to its service, results and failures
  printed over MCP, a tab's own process, the Transcript, the listener and its board, the sources
  writer, the journal's recorder, `PackageManager apply:` of a program's change object, the
  endpoint's workspaces' bookkeeping —, and the residue of `privateSpawn:spec:`, an actor spawned
  with no writer, whose install passes the install point; and, from the re-check of 2026-11-24
  23:37 (probes phase_j and phase_k), the routes by which an evaluation gets the image's code
  counted as its own before replacing it — `notify:` of a plain `#methodChanged` or
  `#classChanged` record for an image method or class (`remember:at:` takes the image's empty
  entry as no other writer's), and a direct `applicationPackages:` request to the notifier's
  service, under `--project` too; hardened as far as the readings show is worth it (D143).

Checks of D143's change (23:15): `Mcp-Server`, `Web-Server` and `Web-Tools` under the reference and
the parallel executor (327 each, 0 failed); the image suite once on a fresh image (2 039, 0
failed); `Conformance-LevelZero` under `--level0` and `--level0=broad` (48 and 82 passed; no
primitive changed); `manytalk`'s `--test serve` (38) and `--test mcp` (16); `tools/plugin_check.py`
(10 of 10), `manytalk lint corpus`, `tools/docs_check.py`; phase X refused, its control unchanged.

### Merged with WS-MV5 and WS-RJ2 (2026-11-24 23:24)

Main at `c7afe80e` (batch E3) merged into the branch, both sides' notes and tests kept.

- *The supervisor's listener.* Under WS-RJ2 the child's host binds its private listener and adopts
  it (`ServicePool::adopt_listener`, with the hop's handshake in `mt-net`); the handle reaches the
  image's setup (`McpHttp class >> serveOn:listenerHandle:…`, `HttpServer >> adoptListenerHandle:`),
  whose process is its first caller and so its holder (`NetOwners`' rule for a handle the table
  never saw), and hands it to the listener actor by a key (`spawnListener`), whose turns accept —
  and hold — every connection, as before the merge. `mt-net`'s pool needed nothing.
- *The page's approval under the supervisor*: `supervisor.rs`'
  `a_page_approval_reaches_the_current_child_and_a_restart_fails_it_closed` — a tab through the held
  port answers an `approvalPending` write and the retry applies it; an approval pending when the
  child is killed fails closed: the new child knows no such number (its prefix is its own,
  `approvalBase`), the page's answer to it is refused and the old call is refused with the restart.
- *WS-MV5's records of files on disk* (`#methodOnDisk`, `#classOnDisk`, `#packageOnDisk`, the
  writer `disk`) pass the notifier's copy: `diskKinds` are of the vocabulary, and a record that is
  on disk keeps the writer `disk` (it changes no writer's entry). What `adopt_changes` takes in is
  written by `disk`, another writer's to a workspace's evaluation as the image's own code is
  (`testAChangeOnDiskIsANoticeRefusesAWriteAndIsTakenInOnTheUsersYes` asserts the refusal). An
  `#adopt` approval is listed in the page like the others (its choices `adopt` and `keep`), and its
  refusals' texts name what it would take in (`whyOf:`).
- The conflicts: the primitive table's count (WS-MV5's two in the middle, this slice's three last),
  `host.rs`' helpers, `ToolSession`'s instance variables (`approvalQueue`, `diskPolled`) and
  appended methods, the page's banner beside the floor notice, the styles, the regenerated
  `WebAssets`, and the documents.

Checks of the merge (2026-11-24 23:31): `Mcp-Server`, `Web-Server` and `Web-Tools` under the
reference and the parallel executor (339 each, 0 failed); the image suite once on a fresh image
(2 051, 0 failed); `manytalk`'s `--test serve` (39), `--test journal` (5), `--test supervisor`
(16) and `--test mcp` (18; about one run in three failed in
`a_scripted_client_in_both_eras_over_real_pipes_and_the_end_of_input_stop`, the supervised child
refusing the `--trace-file` its parent had begun — WS-RJ2's, which this branch does not touch); the browser legs
`''`, `--edit`, `--menus`, `--reload`, `--two-tabs`, `--takeover`, `--cancel`, `--busy`,
`--cancel-evaluation` and `--disk` (10 of 10); clippy for macOS and `x86_64-pc-windows-msvc` with
the tests, rustdoc, rustfmt, `manytalk lint corpus`, `tools/docs_check.py`, `web/embed.py --check`,
`tools/plugin_check.py`.

### A race at a child's start (2026-11-24, WS-MV3b's finding)

`tests/mcp.rs`' scripted client failed about one run in three on WS-MV3b's branch: the supervised
child ran the front's check of the files it would replace (`replaceable`, WS-MC1b's n4) before it
knew it was a child, read the `--trace-file` its parent had opened and was writing, and, meeting
the parent's first line half written (the trace wrote a line in three writes), refused it and
exited 2 — a first start that failed. The child now knows its role first and leaves its parent's
files alone (the parent checked them before it started it), and the trace writes each line in one
write, so that no reader meets half of one. `tests/supervisor.rs`'
`a_supervised_child_leaves_its_parents_trace_file_alone` forces the window: a child started on a
trace file holding half a line, or no trace at all, serves and leaves it untouched (the binary
before the fix refused it, exit 2).

## Implementation notes of slice WS-MV7 (2026-11-25)

The administrator's decisions D144 ("Every writer should be able to overwirte its code without
approval. Maybe we need some writer identification for that.", choosing "Claude Code session
(Recommended)") and D145 ("approve all" for one Claude Code session, "just like the basic
permission system works as well"), K.4 amended above. Begun 2026-11-25 00:36 on main e8a87a3f;
these notes 01:13.

**What was built.**

- **The writer** (D144). `SystemChange class >> writerNameOf:clients:` names the writer the checks
  compare: an MCP workspace's word (`workspace w…`, `evaluation in workspace w…`) stands for the
  Claude Code session that opened it, `Claude Code session <id>`, where the client table names
  one, else for the workspace; every tab's (`browser session 3`, its evaluations) is `browser`;
  any other is its session word (`disk`, `image`, `mcp`). The table — workspace word to client,
  the first naming standing — has three holders, fed together by `McpEndpoint >>
  noteClient:ofHandle:` at `open_workspace` and for the old workspaces the change journal names at
  a start: the endpoint (`writerNameOf:`, used by `othersOf:for:` and the record's new `name`),
  the notifier's service (`SystemChangeNotifier class >> client:ofWorkspace:`, refused to a
  workspace's evaluation; `isAnotherWriter:than:` asks the service, `isSameWriter:as:`, when both
  words are workspaces', its own turns compare in place) and the journal's recorder
  (`McpJournal >> client:ofWorkspace:`). `clientOf:` now drops a placeholder left unexpanded
  (`${…}`).
- **The journal and the restore** (WS-MV3's m5). A line whose writer is a workspace a session
  opened carries `client` (`McpJournal >> clientOfWriter:`); the host's reader takes it as a
  common field — visible ASCII, at most 128 bytes, anything else stopping the reading
  (`read::client_field`) — and `read::last_writers` hands it on. `restoreWriters:` notes each
  entry's client for its old handle, so that a new workspace of the session is the same writer,
  and restores the install point's record too (`SystemChangeNotifier class >> restoreWriters:`,
  where none is known), so that an evaluation is refused another writer's version after a restart
  as before it. A session a crash continued, or a rewind recovered, starts from the session
  before's writers under its own (`read::last_writers_after`): before, a crash in the session
  after a clean stop lost them, and nobody was asked about the code the session before wrote.
- **The browser** (the brief's item 3). Every tab of the page is one writer, the browser — read as
  following from D144's principle, for the administrator to see: the user is one writer across
  their tabs as a Claude Code session is across its workspaces. It is what the writer checks see:
  a workspace's write over any tab's version asks, the dialog naming "the browser (session n)",
  and a workspace's evaluation is refused it.
- **The grant** (D145). `McpApproval` is grantable for an overwrite asked for a workspace a session
  opened (`beGrantable`, the endpoint's `isGrantableFor:`): a third choice, `grantWord` with
  `grantMeaning`, in the dialog's enum under `--approve-in any` and on the page's board (six
  choices); `decisionIn:` reads it as `#grant`, and `decide: #grant` is a yes that grants
  (`isGranting`). Every answer path ends in `approves:targets:yours:`, which records the grant once
  the approved write applies with its targets as shown (`grantFor:`); `settle:decision:answer:for:`
  goes by the approval's decision, and `takeBrowserAnswer:` takes `#grant` for a grantable approval
  and `#revoke` for a grant. A grant — numbered on the approvals' counter, kept in memory alone —
  lets the session's writes skip the question for every other writer's version but the image's
  own code (`ungranted:for:`), from any of its workspaces; it ends at the page's Revoke
  (`revokeGrant:by:`), when the session's last open workspace closes (`endGrantsWithoutWorkspace`,
  in `close:`) and at the endpoint's stop. The listener's `ApprovalBoard` keeps the grants
  (`granted:`, `grantEnded:how:`, `grants`, `revoke:by:`, its answer taking `#grant` only where the
  record offers it, `clear` ending them), `HttpServer` relays them (`grantGiven:`,
  `grantEnded:how:`, `standingGrants`, `revokeGrant:presenting:`, the last from a live tab alone),
  and `ToolSession` answers `grants` in `approvals.list` and `approvals.subscribe`, pushes the
  `granted` and `grantEnded` events and takes `approvals.revoke { grant }`. The page
  (`web/mt-approvals.js`) shows the third button and **Standing grants** with **Revoke**
  (`grantText`, `shownGrants`); `WebAssets` regenerated.
- **Tests.** `McpEndpointTest`: `testEveryWorkspaceOfOneClaudeCodeSessionIsOneWriter` (two
  workspaces of one session overwrite each other's code without a dialog, by save and by
  evaluation; another session, a workspace without a client and two that passed the placeholder
  are asked; the notices stay the workspace's), `testTheSameSessionIsTheSameWriterAfterARestart`
  (a new endpoint, its record restored as the host hands it: the session's own code unasked, an
  entry without a session and a tab's asked, the evaluation refused the tab's, another session
  asked), `testTheTabsOfThePageAreOneWriterAndStayAnotherOne`,
  `testAGrantLetsOneSessionReplaceOtherWritersVersionsUnasked` (the grant by the dialog, later
  overwrites unasked behind the gate, the image's code still asked, another session asked and
  offered its own, no grant without a session, Revoke from a live tab alone, a grant by the page,
  the restart knowing none) and `testUnderTheBrowserSettingTheGrantIsGivenInThePageAlone` (the
  dialog's grant word declined, the page's grant, the grant ending with the session's last
  workspace); `SystemChangeNotifierTest >> testTheWriterIsTheClaudeCodeSessionAndEveryTabIsOne`;
  `McpJournalTest >> testALineNamesTheClaudeCodeSessionOfItsWorkspace`; `ToolSessionTest >>
  testGrantsAreListedGivenAndRevokedFromTheTab`; `HttpServerTest >>
  testAGrantIsGivenAndRevokedOnlyByALiveTab`; `read.rs`'
  `the_last_writers_carry_the_claude_code_session_their_lines_name`; `tests/journal.rs`'
  `the_same_claude_code_session_replaces_its_own_code_after_a_restart_unasked` (a clean stop and a
  new start, as `claude --resume` makes them, then a crash: the session unasked, another session
  and a workspace without one asked); `tests/serve.rs`'
  `a_grant_is_given_listed_and_revoked_in_the_browser_page` (end to end over `serve --mcp
  --approve-in browser`); the browser check's default leg sees no standing grant.

**Departures and readings, each with its reason.**

1. *The notices and the base stay the workspace's* (the brief: "the record keeps the workspace
   too, for the notices' text, but the conflict check compares writers"). Two workspaces of one
   session may be two subagents that know nothing of each other: a workspace still hears of what
   another of its session changed, the gate holds it once, and a write on a base that change made
   stale is still refused `stale`. What D144 removes is the dialog.
2. *Between tabs the compare view stays.* It opens when another tab's change lands under unsaved
   text, which is the page's form of the base's check — what `stale` is for a workspace —, not an
   approval; tabs never asked each other otherwise. Rebasing the editor onto the other tab's
   version without the compare view would let an old unsaved text replace the user's newer save
   unseen; it is listed below, for the administrator's word.
3. *A placeholder names no session.* A skill whose `${CLAUDE_SESSION_ID}` was not substituted
   passes the placeholder itself; two sessions doing so would be one writer, so `clientOf:` keeps
   none, and the workspace is a writer of its own (the hook's `notices` count, keyed by the same
   client, loses nothing: an unexpanded hook argument is another placeholder).
4. *The client is the model's word.* A session that passed another session's id would be that
   session's writer: within D143's reading — the guards are against mistakes, not against a model
   that sets out to get around them —, stated in SECURITY.md and the skill ("pass this session's
   id and no other").
5. *The first naming stands*, in each of the three tables: a workspace's session cannot be renamed.
   A direct request to the notifier's service (WS-MV6's class: `classVarNamed: 'Service'`) can name
   only a handle nobody named, and every workspace is named before its first call, an old one at
   the start before any workspace opens; `client:ofSession:` and `restoreWriters:` join WS-MV6's
   list.
6. *The install point's record is restored too*, beyond the endpoint's: without it an evaluation
   after a restart could replace an application method another writer changed before it, since the
   notifier recorded no writer (and under a project it is no image code). Only where no writer is
   known, so that a change made after the start is never overwritten by the journal's word.
7. *A grant is the session's while it works in this image*: it ends when no open workspace of the
   endpoint is the session's — C.4's idle close after an hour included —, which fails closed; a
   session that opens a workspace later is asked again. Read so from D145's "for as long as the
   session lives in this image", the image knowing a session only by its open workspaces.
8. *A grant is offered only where a session is named*: a workspace without a `client` has no
   session to grant. It covers every other writer's version but the image's own code — the
   browser's, another session's, what `adopt_changes` took in from disk —; `checkpoint`'s accept
   and `adopt_changes`' own approval are never grantable.
9. *The grant is recorded when the user's yes is taken for its write* — the targets as the user
   saw them —, just before the write is applied (whose base may still refuse it), not at the
   answer: where a target changed meanwhile, nothing is recorded, and the new question offers the
   grant again (corrected by the review, n4).
10. *Grants are numbered on the approvals' counter*, under the endpoint's prefix (WS-MV3b's n1), so
    that a grant's number never names an approval on the page, and a page that outlived a
    restart finds no grant of the old child's.
11. *A hook that answers the dialog can choose the grant*, as it can choose `replace`: the dialog's
    limit (WS-MV3's M3) holds for it too; under `--approve-in browser` the dialog offers no grant.

**Checks** (the Mac, no timed runs; 2026-11-25 01:25). The image suite once on a fresh image under
the reference executor (2 060 tests: 1 930 passed, 130 skipped, 0 failed); `Mcp-Server`,
`Web-Server`, `Web-Tools` and `Kernel-Tests`' `SystemChangeNotifierTest`, `CodeRegistryTest` and
`PackageManagerTest` under the parallel executor (401, 0 failed; under the reference executor before
the last corpus change too); `cargo test -p manytalk` for the unit tests (126), `--test mcp` (18),
`--test serve` (40), `--test journal` (6) and `--test supervisor` (17); clippy for macOS and
`x86_64-pc-windows-msvc` with the tests, rustdoc, rustfmt; the browser legs `''` (its
`approvals.ok` with no standing grant) and `--two-tabs` on throw-away servers (2 of 2);
`tools/plugin_check.py` (10 of 10); `tools/tests` (587); `manytalk lint corpus`; `web/embed.py
--check`; `tools/docs_check.py`; `cli_doc_check`.

**For the administrator.**

- *Built by slice WS-MV8* (the administrator's decision D146, 2026-11-25; see its notes below),
  first listed here as not built (D144's option text): a plugin setting for a fixed writer name for
  all of one's sessions. It is the `userConfig` option `writer`, `ClaudeMCP` by default, passed as
  `--writer`; the name is noted as the workspace's writer client in the three holders and the
  journal's lines, and the grant is the name's.
- *Not built*: between tabs, rebasing an editor under unsaved text onto another tab's change
  instead of the compare view (departure 2).
- *D145's defaults*, for the administrator to confirm or change: the image's own code still asks;
  a grant is not kept across a restart; it never opens the gate.
- *For the administrator's Claude Code session* (no agent ran Claude Code): that
  `${CLAUDE_SESSION_ID}` in the workflow skill's text is the same after `claude --resume`, that the
  prompt hook's `${session_id}` is that same id (the stdio binding of the review's m3 rests on it),
  that after `--fork-session` a workspace opened with the parent's id is told `clientRefused` once
  the hook ran, and that the dialog shows the third choice of the enum.

### After the review (2026-11-25 01:50)

The review asked for M1 before the merge and for m1 to m3 fixed or stated; its probes are tests
now.

- **M1: a keep stands before the grant.** `approves:targets:yours:` checked the grant before it read
  the call's own answer: with two approvals of one session pending, a grant given on one let the
  other's write through on its retry answered `keep`, its approval left on the page, and so did the
  model's repeated call after the page's no. The answer is read first now (`answeredApprovalOf:`):
  a keep declines the write and its approval leaves the page whatever grant covers it; a question
  asked before a grant and unanswered is applied under it, withdrawn from the page.
  `testAKeepStandsBeforeTheGrant` (the dialog's keep, the page's no, the withdrawn question).
- **m1: the record outlives sessions that change nothing.** A new session restored its writers from
  `previous/1`'s lines alone, and the start record's writers were never journaled, so one session
  without changes erased the record. The host now carries them into the new session's first line,
  a new kind `writers` at seq 1 in unit 0 (`Journal >> carry_writers`, as many as fit half a line's
  limit; `read::check_writers`, `last_writers` reading it under the later lines), so the guide's
  "outlives a restart" holds over any number of sessions. `journal.rs`'
  `the_latest_writers_outlive_sessions_that_change_nothing` (a tab's save still the browser's, a
  session's still its own, after two empty sessions), and `tests/journal.rs`' restart test with two
  empty sessions.
- **m2: `image_info` names no workspace's `client`.** Another session's id names its writer; only
  `open_workspace` answers a workspace's own. `testImageInfoNamesNoWorkspacesClient`.
- **m3: a fork copying its parent's id.** `client` is the model's argument, copied from the skill's
  text, so a session forked with `--fork-session` would pass its parent's id and be its parent's
  writer, grant included. Over **stdio**, where the channel's one client is one Claude Code session,
  the image now binds a workspace to the session id the plugin's `UserPromptSubmit` hook names
  through `notices` — Claude Code's own `${session_id}`, which the model does not write
  (`channelClient`, the latest the hook named): a workspace opened after it with another `client` is
  a writer of its own and is told so (`clientRefused`, `boundClientOf:`). **The limit**, stated in
  SECURITY.md, the guide and the skill under D143's reading: over HTTP (`serve --mcp`), where every
  holder of the token is one client (D.3) and nothing ties a request to a session, before the hook
  first ran, with hooks off, or where its `${session_id}` is not substituted, the `client` is taken
  as given, and a fork shares its parent's writer. `testAWorkspaceIsBoundToTheSessionTheHookNamed`.
- **n1**: only a UUID names a session (`McpEndpoint class >> isSessionId:`), so that
  `$CLAUDE_SESSION_ID` or `unknown` is a writer of its own (`testOnlyASessionIdNamesASession`).
- **n2**: an approval whose targets are all the image's own code offers no grant
  (`isGrantableFor:others:`; `testAnApprovalOfTheImagesCodeAloneOffersNoGrant`).
- **n3**: a replay notes its line's `client` for its workspace before it writes
  (`noteClientOfLine:`), so that the replayed line names the session too, though its workspace wrote
  nothing before the unit recovered to.
- **n4**: `McpWorkspace`'s comment says that its client decides the writer; the dialog under
  `--approve-in browser` names the grant, the page's alone; departure 9 corrected above; and
  `tests/journal.rs`' `the_writers_after_rewind_image_are_the_units_and_a_replay_names_its_session`
  (the same session unasked after `rewind_image`, another session and a workspace of its own asked,
  the replayed line's `client`).
- **m5, the re-check's** (2026-11-25 02:05): the channel kept the first id the hook named, so after
  `/clear` or a `/resume` inside the same Claude Code process — the hook then names another session
  — that session's workspaces were refused their client and the hook counted none of their notices.
  The binding is the latest id the hook named now; a workspace opened under the earlier id stays
  that id's writer. `testTheBindingMovesWithTheSessionTheHookNames`.

- **The batch check's failure** (2026-11-25 02:50): `testAFullFeedLeavesAGapEntryAndTheReplySaysSo`
  counted 101 for 100 once, in the image suite under the verifying binary at 15 workers with
  `MANYTALK_GC_STRESS=10000`. Not the feed's bound: the counting queue has one producer, the
  notifier's turns, and each value is put or counted once. The test flushed the notifier as soon as
  it saw the evaluation's hundredth binding, but a binding's record is sent after the binding, from
  the evaluating process; a flush between the two publishes the advance as a gap of 1 — by design,
  "more notices, never fewer" (WS-MV1's review) — and the record comes after it, both counted. A
  probe (an evaluation binding 300 times, flushed after each binding it sees, a counting queue large
  enough) showed 300 records and 9 to 16 gap marks in each of five runs at 15 workers. The test no
  longer flushes there (the reply's own settling flushes after the evaluation returned) and settles
  the notifier before its feed subscribes; 25 runs of `Mcp-Server` under the verifying binary at 15
  workers with the stress passed before the fix and after it (the failure needs the whole suite's
  timing).

Checks of the fixes (2026-11-25 01:58): the image suite once on a fresh image (2 065 tests: 1 935
passed, 130 skipped, 0 failed); `Mcp-Server`, `Web-Server`, `Web-Tools` and `Kernel-Tests`'
notifier, registry and manager tests under the reference and the parallel executor (406 each, 0
failed); `cargo test -p manytalk` for the unit tests (127), `--test mcp` (18), `--test serve`
(40), `--test journal` (7) and `--test supervisor` (17); clippy for macOS and
`x86_64-pc-windows-msvc`, rustdoc, rustfmt; `tools/plugin_check.py` (10 of 10); `manytalk lint
corpus`; `tools/docs_check.py`; `cli_doc_check`; `web/embed.py --check`.

## Implementation notes of slice WS-K42 (2026-11-25)

Two findings of an application session that works on its project through the tools: no tool changed
a package once defined — `define_package` took `base: "absent"` alone (WS-MV3's departure 8), so a
package's comment and `#requires` were edited by hand, which the server then reported as
`filesChanged` —, and a package defined during a run joined `image_info`'s `applicationPackages` and
`run_tests`' default set only at the next start, although B.4 counts it as the application's. Both
complete what this record states (K.4 item 3 names "`define_package` of an existing package" among
the writes that carry a base); no decision of the administrator was needed. Begun 08:14 on main
31ed66a5; these notes 08:43.

**What was built.**

- **`define_package` on the package's base redefines it** (`McpEndpoint >> definePackage:`). The
  base is the one `list_packages` answers; `absent` defines a new package as before, and `absent`
  for a package that exists stays refused `stale`. On a base the endpoint checks it
  (`refusesBase:of:for:`), asks the user where another writer changed the record last
  (`approves:targets:yours:`, the dialog's difference from their record to the one the call would
  leave, `proposedRecordOf:for:`), and asks `code.definePackage` with `redefine: true` under the
  expectation it read before the check (`expectationsOf:`), so that the manager's turn compares the
  record once more. The reply carries the package's new base, and since this slice a definition's
  reply does too. The gate holds the call as every write (it was among K.4 item 2's tools already).
- **`code.definePackage { …, redefine: true }`** (`ToolSession >> redefinePackage:args:id:`): under
  a project a kernel package is refused (`kernel`, B.5); `requires` or `comment` absent keeps the
  record's value (`null` requires nothing, or removes the comment), read from the record just before
  the request; one `PackageManager apply:` of `PackageDefinition redefining:requires:comment:`; the
  answer `{ name, epoch, change }`; after a change the `package.st` is written (`syncPackage:`).
  Without `redefine` a name the registry holds stays refused, so the browser's New package… — which
  sends no `redefine` — never redefines one; its calls are unchanged.
- **The manager's turn** (`PackageManager >> applyPackageRedefinition:`): notFound for a package the
  registry does not hold; refused, before effect, for a requirement it does not hold or one that
  would make the package require itself (`requirementCycleOf:through:`, the cycle named: "Shapes
  requires Geometry, which requires Shapes"); the record replaced by one of the given requirements
  and comment and the record's own policies — a package of the image may be `#classic` —;
  `#noChange` when the record would stay as it is (no record, no journal entry, no file written).
  Inside a transaction the request is refused as every request to the manager is.
- **A package's state carries its comment** (`PackageManager >> priorStateOfPackage:`; since the
  review, n1, below): the journal's prior state of a package and the expectation a write carries
  were `{ #package. name. requires }`, so a comment changed between a base's check and the turn, or
  since a journal entry was made, would have passed; both are now `{ #package. name. requires.
  comment }`.
- **The application's packages follow the tools** (`SourcesWriter >> noteApplicationPackage:`,
  `forgetApplicationPackage:`). The writer stays the one source of the names, which every session
  asks before every change and for `test.run`'s default (the front's own and the list it forwards to
  a workspace's evaluator), and `image_info` reads through its session. Under a project a package
  joins the names when its `package.st` is written after a definition or a redefinition
  (`syncPackage:`) and leaves them with its removal (`packageRemoved:`). The host's names are kept
  apart (`project`), so that a project's package removed and defined again joins again.
- **The tests.** `PackageManagerTest >> testAPackageIsRedefinedInPlaceThroughTheManager` (the record
  replaced, the policies kept, `#packageChanged` published, `#noChange`, notFound, an unknown
  requirement, a cycle through another package and the package itself, a transaction, the value);
  `ToolSessionTest >> testRedefinesAPackagesRequirementsAndComment` (the comment alone, the
  requirements alone, the comment removed, `noChange`, the `package.st` each time, every refusal, a
  call without `redefine` refused) and
  `testUnderAProjectTheApplicationsPackagesFollowItsDefinitions` (a kernel package refused, the
  names and the forwarded list after a definition and a removal, a kernel package and an unknown one
  never joining); `McpEndpointTest >> testDefinePackageOnItsBaseRedefinesIt` (both redefinitions,
  the stale and mistyped bases, the manager's refusals, a kernel package under a project, workspace
  B's notice — `packageChanged`, who, the record, the base — and A's none, a comment changed after
  the check refused in the turn), `testRedefiningAnotherWritersPackageAsksTheUser` (the dialog's
  difference, keep, replace on the retry; a package the image was built with asking without a
  project, the dialog naming the build) and
  `testTheApplicationsPackagesFollowDefinePackageAndRemovePackage` (`image_info` and `run_tests`'
  default after `define_package` and after `remove_package`);
  `McpJournalTest >> testAPackagesRedefinitionIsALineThatSaysSo`; the host's
  `journal::read::tests::a_packages_redefinition_is_its_latest_change`.

**The change kind: `#packageChanged`, a new one.** A redefinition is a package's record changed in
place, as `#classChanged` is a header's change in place beside `#classDefined`. Publishing
`#packageDefined` again would have told every consumer that a package came into being that was there
already: the dependency registry would notify the workspaces that registered the package's classes
(`CodeAspect`: a definition touches the record, the packages, the classes and the package; a
redefinition touches the record, the packages and the package, its classes being as they were), the
notices would read "defined" for a package Claude may have just read, and the journal's latest
writers could not tell a definition from a change. The new kind needed: `SystemChange` (`kinds`,
`advancesOf:` — no epoch advance, as the other package kinds —, `isPackageChange`), `CodeAspect`,
the notices (`wordsOfChange:` "redefined"; a package's definition or redefinition now carries the
record's text and its base, `addPackageVersionOf:`), the journal (`McpJournal` writes `redefines:
true` into the `packageDefinition` line of a redefinition and nothing into a definition's, so old
lines read as before; the replay maps it to `redefine`, `argumentsOfChange:`; the host's reader
takes the key and an installed `packageChanged` record, and names the latest writer of a redefined
package with that kind), and the page (`CLASS_KINDS`, `PACKAGE_KINDS` and `changeSubject` in `web/`,
their mirror in `tools/browser_check.py`, `WebAssets` regenerated: a tree refresh, as a package's
definition gets).

**Why no new route is open to an evaluation** (WS-MV6, the re-check of 2026-11-24 23:37; corrected
after the review, below). The new change form is one: a workspace's evaluation, through its own
`PackageManager apply:` of `PackageDefinition redefining:…`, changed the record of another
workspace's package unasked, a package the image was built with, and under a project a kernel
package's, which the tool refuses — before the slice an evaluation changed no existing package's
record. It is refused now, before the request, at the class-level checks of an evaluation's changes
(`PackageManager class >> redefinitionConflictOfEvaluation:`, `CodeChangeConflict` pointing to
`define_package`), as its removal of the image's class is. The notifier's set of the application's
packages (`SystemChangeNotifier applicationPackages:`, which the host's setup sends and a
workspace's evaluation is refused) is not touched, and need not grow: its one use,
`isImagePackage:`, counts as the image's own code only a package the image was built with
(`Smalltalk packages`), so a package defined at run time is never the image's code whatever the set
holds. The names that grow are the sources writer's, and they grow only on the front's own path — a
definition or redefinition through `ToolSession` asks `syncPackage:`, a removal `packageRemoved:` —
and only within what is already true: a name joins only for a package the registry holds that is the
application's anyway (one the host named, or one that is no package the image was built with), and
leaves only once the registry no longer holds it; a name of the host's joins again as soon as the
registry holds its package again, however it was defined (`rejoinProjectPackages`, the review's n2).
So whoever sends the writer those requests changes, for a package the registry holds, no decision of
the kernel's rules — `ToolSession >> isKernelPackage:among:` and the writer's `mayWrite:` treat
every package of the host's and every run-time package as the application's, as before the slice,
and a package of the kernel never joins —, only the report and the default selection of tests. The
one difference is a package of the host's while the registry holds none of that name, after its
removal: the tools then take the name for the kernel's, so that a refusal for a package that does
not exist reads `kernel` rather than `notFound`. No request was added to the notifier's protocol;
the writer's new methods only add or drop names under those guards.

**Readings, each with its reason.**

1. *The redefinition is a `PackageDefinition` that says so* (`redefines`), not a new code change
   class: the manager's one dispatch stays `applyPackageDefinition:`, and the journal's line stays a
   `packageDefinition` whose reader needed one optional key. Its requirements and comment are given
   whole — the session fills an absent argument from the record —, so the journal holds the record
   the change made and a replay remakes it exactly.
2. *An absent argument keeps, `null` clears.* The tool's schema lets `null` through for any type;
   `requires: null` (or `[]`) requires nothing, `comment: null` removes the comment.
3. *A package the image was built with is the image's own code without a project* (D143, extended to
   a package's record: `McpEndpoint >> isImagePackageRecord:`), so its redefinition through the
   tools — and its removal, which `remove_package` already guarded by the same approval — asks the
   user, the dialog naming the build, as `define_class` of such a class does; an evaluation is
   refused any redefinition (the review's M1). Under a project none asks: the kernel's records are
   refused before effect (B.5) and the application's are its own; asking first would have the user
   approve a write that is then refused.
4. *The plain definition's answer is unchanged* (`{ name, epoch }`): the browser and its tests read
   it so; the redefinition's adds `change`.
5. *A package defined by an evaluation's own `PackageManager apply:` does not join the names*: no
   file is written for it (F.3), and the names follow what the tools wrote. It is the application's
   for B.5's rules all the same — and since the review (n2) a name of the host's it defines again
   joins them again, so that it is never the kernel's while it exists.
6. *A package's record changed on disk is taken in since slice WS-K45* (until then WS-MV5's
   `adopt_changes` and the page's Load from disk… left `package.st` to a restart): a redefinition
   of a package whose `package.st` differs on disk is still refused `conflict` like any write of a
   target whose file changed, until the file is taken in — its requirements and comment as a
   redefinition, through the same `PackageManager apply:` and checks ("Implementation notes of
   slice WS-K45", below).

Checks (2026-11-25 08:52; targeted, the integrator's batch runs `scripts/check.sh`): `Mcp-Server`
(109), `Web-Tools` (147) and `Web-Server` (103) under the reference and the parallel executor, 0
failed; `Kernel-Tests`' `PackageManagerTest`, `PackageTest`, `SystemChangeNotifierTest`,
`CodeRegistryTest` and `ClassDefinitionTest` under both (105 each, 0 failed); the image suite once
on a fresh image (2 073 tests: 1 943 passed, 130 skipped, 0 failed); `cargo test -p manytalk` for
the unit tests (128), `--test mcp` (18) and `--test journal` (7); clippy, rustdoc and rustfmt for
`manytalk`; `manytalk lint corpus`; `tools/plugin_check.py` (10 of 10, its generated files written);
`tools/docs_check.py`; `cli_doc_check`; `web/embed.py --check`; `test_browser_check`.

### After the review (2026-11-25 09:41)

The independent review of 44d87f12 (merge after M1), each finding with its fix:

- **M1, an evaluation redefined a package's record unasked.** `conflictOfEvaluation:` listed no
  `#packageDefinition`, so a workspace's evaluation could `PackageManager apply:` a redefinition of
  another workspace's package (`#packageChanged`), of `Kernel-Tests` without a project — the image's
  own code by reading 3 — and of `Kernel-Objects` under a project, which the tool refuses as the
  kernel's. A workspace's evaluation or test run is now refused any redefinition before its request
  (`PackageManager class >> redefinitionConflictOfEvaluation:`, `CodeChangeConflict` pointing to
  `define_package`), unconditionally: the notifier keeps no writer of a package's record to ask by,
  and before the slice no evaluation changed an existing package's record at all. An evaluation's
  definition of a new package stays its own.
  `McpEndpointTest >> testAnEvaluationDoesNotRedefineAPackagesRecord` (another workspace's package,
  `Kernel-Tests`, the image class's removal as the control, a new package allowed) and
  `testAnEvaluationDoesNotRedefineAKernelPackagesRecordUnderAProject`, the review's probes.
- **n1, a replay's prior state left out the comment.** A replayed comment-only redefinition would
  have overwritten a comment changed since. A package's state is now `{ #package. name. requires.
  comment }` (`priorStateOfPackage:`), in the journal's prior state and in a write's expectation
  alike, so the replay is refused `stale` where either differs; the expectation's own comment entry
  for packages, which this slice had added, is gone (a class's is unchanged). A journal line of a
  package change written before this fix names the older state and is refused on replay.
  `McpJournalTest >> testAReplayedRedefinitionExpectsTheRecordsComment`.
- **n2, a removed package of the host's.** Made right where it exists: a name of the host's that a
  removal dropped joins the writer's names again as soon as the registry holds its package again —
  defined again through the tools or by an evaluation's own `apply:` —, checked when the names are
  asked (`SourcesWriter >> rejoinProjectPackages`, a request to the registry only while such a name
  is missing), and the writer writes its files meanwhile (`mayWrite:`). Stated exactly where it does
  not: while the registry holds no package of that name, the tools take the name for the kernel's
  (the class comment and "Why no new route" above).
  `McpEndpointTest >> testAProjectsPackageRemovedIsTheApplicationsAgainOnceDefinedAgain`, the
  review's third probe.
- **n3, the tab's path and the replay end to end.** A tab's `code.definePackage` with `redefine` is
  recorded under the tab's writer, `browser session N`, as the same tab's `code.save` is — the
  writer every tab's change carries, which the notifier and the endpoint take as the browser's
  (D144) —: nothing to fix.
  `ToolSessionTest >> testATabsPackageRedefinitionIsRecordedAsItsOtherChanges` over a durable
  session; `tests/journal.rs`
  `a_packages_redefinition_is_replayed_only_while_its_record_is_as_it_was` (a redefinition, the
  crash, `replay_entry` refused while the comment differs and applied once the record is as it was,
  the `package.st` written again).

Checks of the fixes (2026-11-25 09:49): `Mcp-Server` (113), `Web-Tools` (148) and `Web-Server`
(103) under the reference and the parallel executor, 0 failed; `Kernel-Tests`' package and change
tests under both (105 each, 0 failed); the image suite once on a fresh image (2 078 tests: 1 948
passed, 130 skipped, 0 failed); `cargo test -p manytalk` for the unit tests (128), `--test mcp`
(18) and `--test journal` (8); clippy, rustdoc and rustfmt for `manytalk`; `manytalk lint corpus`;
`tools/plugin_check.py` (10 of 10); `tools/docs_check.py`; `cli_doc_check`; `web/embed.py --check`.

## Implementation notes of slice WS-CC3 (2026-11-25)

Begun 08:14 on branch `ws-cc3` from main 31ed66a5; these notes 08:36. Two observations of an
application session that served its project through a server entry of its own: the plugin's hooks
(`hooks/hooks.json`, J.5, K.4 item 7) name `plugin:manytalk:image` alone, so such a session got no
automatic `checkpoint` and no `notices`; and `manytalk mcp --web-port` opened no browser where
`serve --open` does (ADR-021 G.4). The entry of its own was needed because a checkout's
`target/release/manytalk` found no corpus (B.2's note above) and because the plugin's entry could
not start the browser tools. No decision of the administrator's was needed.

**What was built.**

- **`manytalk mcp --open`** beside `--web-port`: once the browser tools serve, the default browser
  is launched on their URL with `serve --open`'s launcher (`serve::open_browser`; macOS
  `/usr/bin/open`, Windows `cmd.exe /d /c start` from the system directory, ADR-024 B.3), standard
  error naming the port, never the token; a launch that fails is a note. The URL carries the page's
  token and the launcher's argument is visible to local `ps` for a moment (SECURITY.md), so it is
  opt-in, as `serve`'s. **Once per command** (`mcp::OpenBrowser`): the first supervised child's
  first image alone opens it — a child restarted after a crash or a hang (its start line names the
  restart, J.6) and the image a `rewind_image` restarts in the same child (J.7) open nothing,
  though their listener has a new token (and with port 0 a new port), which standard error says,
  naming the token file or saying that the URL is in no file.
- **`--token-file` optional with `--open`.** The file's readers, read for this: a script or test
  that connects to the page (`tests/mcp.rs`, `tests/supervisor.rs`) and the person after a restart,
  since the browser opens once; neither the plugin, the skills nor the image read it. So
  `--web-port` needs `--token-file` or `--open`, and `--token-file` or `--open` without the browser
  tools is a usage error (exit 2). Without the file no file holds the page's token, which suits
  the guide's advice to keep the page's token from Claude (D142's browser approval).
- **`--browser on|off`**, the plugin's flag: `on` is `--web-port 0 --open` in one word, a
  `--web-port` given beside it keeping its port; `off` is neither and undoes nothing given. Read as
  `--watch` is (WS-MV3's departure 9: a string the plugin's `.mcp.json` always passes, `true` and
  `false` taken, a placeholder left unexpanded `off`; `mcp::parse_browser`).
- **`serve --mcp --open`** had it already: `announce` opens after the serving line, and under
  `--project --mcp` the supervisor announces once, when its first child serves, the restarted
  child serving the same URL (J5 (b)). Now tested so.
- **The plugin's option `browser`** (`off` by default), passed as `--browser
  ${user_config.browser}`; its text: "on or off (the default). On: the image also serves the browser
  tools (the system browser, workspaces, the Transcript, the processes) on a free port of 127.0.0.1
  and opens your default browser on them once the session's image serves, so that you watch
  Claude's changes as it makes them and work beside it. The page's address carries its token, which
  the browser's launch shows other local processes for a moment: leave it off on a shared machine.
  After the image restarts (a crash, /manytalk:rewind-image) the page no longer answers; reconnect
  the server in /mcp to open it again." The `manytalk` option's text names a checkout's binary too.
  `tools/plugin_check.py` knows the option and the argument.
- **A checkout's binary finds its corpus** (B.2's note): `default_kernel` through
  `session::find_corpus`, the order kept; `ensure_image` unchanged (the review's m1, below).
- **The test knob `MANYTALK_OPEN_STUB=FILE`**: `--open` launches nothing and appends the URL it
  would open to the file (created 0600), so that the tests count the opens; a debug build's alone
  since the review (m2).
- **The hooks for an entry of one's own**: the guide's section 5.1 gives them to copy into the
  project's `.claude/settings.json` with the entry's server name, from Claude Code's hooks and MCP
  pages (read 2026-11-25): an `mcp_tool` hook's `server` is "Name of a configured MCP server", a
  plugin's in the scoped form `plugin:<plugin>:<server>`, a project's `.mcp.json` server or one
  `claude mcp add` made by its own name; a hook whose server "isn't connected" fails — an MCP
  failure, non-blocking without `onFailure: "block"`, which has no effect on `Stop`; the page names
  a transcript notice "`<hook name>` hook error" for events such as `PreToolUse` and no silent
  skip —; plugin hooks merge with the project's and a matching event's hooks run in parallel, a
  plugin's copy of a handler kept apart. Since the review (M1) the guide says when an entry of
  one's own is for: another directory, where both servers run and both sets of hooks are harmless,
  or other flags for the session's own project, where one of the two servers must be off, and
  which and at what cost; the plugin's options come first.

**Departures and readings, each with its reason.**

1. *The browser opens once, also across a rewind.* The brief asked for once across the
   supervisor's restarts; a rewind restarts the image in the same child (J.7) with the same
   consequence — a new token —, and one rule is easier to state than two. Without a token file the
   page is then reached again by reconnecting the server, which opens the browser afresh.
   Reopening after a restart where no file holds the URL was weighed and left to the administrator.
2. *The child decides, by its start line.* The first child opens; a restarted one, whose start
   line names the restart, does not: no new field in the start line, and the URL with its token
   never crosses the pipe. `serve --project --mcp`'s parent, which holds the URL, opens it itself.
3. *`ensure_image`'s corpus followed the checkout rule too* — withdrawn after the review (m1): a
   checkout's binary in a directory without `project.st` then wrote a kernel image of 17 MB into
   it. It fails there again, naming the places it looked; a release binary serves the
   `kernel.mtimage` beside it and writes nothing.
4. *The checkout is recognised by its files, not by its name or its git directory*: the
   workspace's manifest with a `[workspace]` table and `crates/manytalk/Cargo.toml` beside
   `corpus/`, under the executable's `target/<profile>/`.

**What the record does not settle, for the administrator's Claude Code session** (its steps in the
workspace's scratch, outside the repository; no agent ran Claude Code): the plugin's entry with
`browser` `on` and a checkout's binary in `manytalk` opening the browser and firing the hooks;
whether Claude Code shows a hook error at every prompt with the plugin's server disabled; a
project's own entry with the copied hooks closing units (`image_info`'s journal).

**Tests.** The parser's (`cli::tests::parses_mcp_open_and_browser`: `--open`, `--browser` and its
placeholder, the token file's rule, the refusals), `OpenBrowser`'s once-rule, the stub's file,
the checkout rule found and not found over a fake layout (`project::tests`) and on the binary Cargo
built (`tests/project.rs`, from a directory without `corpus/`), `--browser on` over real processes
with a stub opener — one open on the page's URL, which serves the page, none after a
`rewind_image` nor after the child's crash, the token on no line of standard error
(`tests/supervisor.rs`) — and `serve --project --mcp --open` across a restart (one open);
`tools/plugin_check.py`'s test of the option and its argument.

**Checks** (2026-11-25 08:44): `cargo test -p manytalk` for the unit tests (131), `--test cli`
(4), `--test project` (6), `--test mcp` (18), `--test serve` (40) and `--test supervisor` (18);
clippy for macOS and `x86_64-pc-windows-msvc`, rustdoc, rustfmt; `tools/plugin_check.py` (10 of
10) and its tests with `cli_doc_check`'s; `tools/docs_check.py`; `cli_doc_check`.

### After the review (2026-11-25 09:13)

The review asked for M1 before the merge and m1 to m3 and n1 to n4; what changed (begun 09:02):

- **M1: an entry of one's own on the session's project races the plugin's server.** Both take
  `build/mcp.lock` (`ProjectLock::take_or_mark`) and whichever starts first writes, so an entry
  chosen for `--approve-in browser` could be the read-only one. The guide's section 5.1 now puts the
  plugin's options first (a checkout's binary in `manytalk`, `browser` `on`: no entry of one's
  own), keeps an entry of one's own for another directory — both servers run, both sets of hooks
  harmless — or for other flags on the session's project, where one of the two must be off: the
  plugin's server in `/mcp` (the skills stay, its hooks fail at every prompt and turn's end), the
  plugin for oneself in the project (`claude plugin disable manytalk@manytalk --scope local`, its
  skills gone with it), or the entry. Nothing claims the plugin's server read-only but where the
  lock makes it so (`serve` started first, section 5). The administrator's steps say the same.
- **m1: no kernel image written into any directory.** The checkout rule left `ensure_image`
  (departure 3 withdrawn): outside a project a checkout's binary fails again with the error naming
  every place it looked; under a project it builds into `<project>/build/` as before.
- **m2: the stub is a debug build's.** `MANYTALK_OPEN_STUB` is compiled under `debug_assertions`
  alone, and refuses a link or anything but a regular file at its path; the shipped binary has no
  such knob. `tests/supervisor.rs`' open-once test is ignored in a release build, and the `serve`
  restart test leaves `--open` out there, each saying so.
- **m3: the URL's shape is checked before any launcher.** `serve::open_browser` launches only
  `http://127.0.0.1:<port>/?token=<32 hex digits>` (port 1 to 65535), on every platform, before
  the stub too: the image's setup answers the URL, and application code runs before it (B.7).
  `only_the_page_url_shape_is_launched` tests the refusals (another scheme or host, no or a zero
  port, a path, a token of another length, trailing text, options, a newline).
- **n1** `McpStdio`'s comment names `--open`; **n2** development.md says the stub covers every
  `--open`; **n3** the guide quotes what the hooks page says of a server that "isn't connected"
  and leaves a disabled one's notice to the administrator's session; **n4**
  `the_working_directory_the_executable_and_kernel_come_before_the_checkout` tests the order
  (`session::find_corpus_from`) and `--kernel` first, the integration test says when and why it
  skips, and the rule's documents note that a `CARGO_TARGET_DIR` naming another checkout's
  `target/` takes that checkout's corpus.

Checks of the fixes (2026-11-25 09:12): `cargo test -p manytalk` for the unit tests (132), `--test
cli` (4), `--test project` (6), `--test mcp` (18), `--test serve` (40) and `--test supervisor`
(18), and `--release --test supervisor` (the open-once test ignored, as said); clippy at the
default features in debug and release and for `x86_64-pc-windows-msvc`, rustdoc, rustfmt;
`tools/plugin_check.py` (10 of 10) and its tests with `cli_doc_check`'s; `tools/docs_check.py`;
`cli_doc_check`. `McpStdio`'s comment is the one corpus change (n1, at the review's request).

## Implementation notes of slice WS-K43 (2026-11-25)

Two findings of the TESSERA session (its finding 2 of 2026-11-24 22:56 and its observation of
2026-11-25 00:4x): a class whose class side overrides `name` was stranded for the code tools, and
`class_references` did not find code still bound to a removed class. No decision of the
administrator was needed; the integrator chose to keep the override legal (D6) over refusing it
before effect. Begun 2026-11-25 08:14 on main 31ed66a5; these notes 08:54.

**What was built.**

- **The defined name** (ADR-021 C.5, C.6; §28.6.6). `Behavior class >> nameOf: aBehavior`
  answers the name a class was defined and bound under — its NAME slot's Symbol, `'Foo class'` for
  its metaclass, what `Behavior >> name` answers — through the new primitive `behaviorNameOf`,
  which takes the class as its argument and sends it nothing (the sibling of WS-MV3b's
  `objectClassOf`; last in the kernel table, mt-tx's registry 281 with 152 transactional — 285
  and 156 with the review's four —,
  `corpus/PRIMITIVES.md`, a Level 0 guard as `objectClassOf` is). A selector on Behavior would
  not do: the class's own class side could override it again. `Behavior >> name` and
  `Metaclass >> name` stay as they were: what an application's `name` answers, and its
  metaclass's after it, is its own business.
- **The sweep**, in commits of its own. Every place where the code tools, the change records and
  the files take a class's name reads it through `nameOf:`: ToolSession (`isRetiredClass:`, the
  class lookups `classNamed:` and `classNamed:identityHash:`, `code.classes`' entries and
  duplicates, `code.class`, `definitionOf:` and the export's headers and paths, `code.findClass`,
  `code.references`, the replies' texts, the inspector's and the stack's `className`, the
  headers' updates and stale checks), SourcesWriter (the class file's path, its header extras, the
  warning), PackageManager (`isRetired:`, the removal's `removeKey:`, every result's `className`,
  the rename check, the subclasses' names, the journal's prior state, `classesInPackage:`, the
  selector index), `SystemChange`'s, `MethodSave`'s and `MethodRemoval`'s `className` (the
  records' keys, D144's writers, the journal's lines and replay), SystemChangeNotifier,
  CodeAspect's references, `Class`'s conflict checks and error texts, `Behavior >>
  isCodeModifyingCaller:`, and `SystemDictionary >> classNamed:` and `allClasses`. The in-image
  compiler too (a separate commit): ScopeAnalyser's `className` — the model's class, which the
  assembling primitive compares with the class's NAME slot, so that a save into a class with the
  override was refused "the model is compiled for …" — and its chain's names, BoundaryRules' and
  Recompiler's sorts. McpEndpoint and the journal's host take the names the records carry, now
  the defined ones; recovery reads the files, which carry them.
- **The warning.** A save of a class-side `name` (`code.save`, `nameWarningsOf:in:`) and a
  definition or a new version whose class side defines it (`code.defineClass`,
  `addClassWarningsOf:into:`) warn that the class may answer another name than its defined one
  and that the tools, the change records and the files go by the defined name. Never refused.
- **Code bound to a removed class.** `code.references` (`class_references`) walks once
  (`referencesTo:binding:`) and answers, beside the methods holding the name's bound binding, the
  methods whose literal frame or a block's holds a retired binding of the name
  (`isRetiredBinding:of:current:`: a `{ key. value }` binding of that key whose value is a class of
  that defined name, other than the bound one), under `retired` — paged as the methods are since
  the review, each row with `retiredVersion { name, version, identityHash }`, under which `describe_class` reads the
  removed version —, `retiredTotal` and `retiredText`: saving such a method again with its source
  rebinds it. The three keys come only when there are such methods; a name no class is bound to
  is answered so too while a method holds a retired binding of it, `notFound` otherwise.
  `code.removeClass` answers `retiredReferences` (and a warning when there are any) and
  `code.defineClass` of a name another linked class had warns with their count and the fix
  (`retiredReferencesText:of:bound:`). Nothing rebinds by itself (§28.6.2).
- **How C.5 rebinds.** `classBind` (`mt_interp::primitives::system::class_bind`) rebinds a bound
  name in place: the existing binding object takes the new class as its value (`rebind`). The
  methods compiled before a new version hold that binding, so they refer to the new version and
  are listed among the bound references — a new version leaves no retired binding. Only a removal
  (`globalRemove`, which takes the table's entry out and leaves the binding its value) followed by
  a definition (`prepare_global_binding`, a fresh binding) does. ADR-021 C.5 and C.6 say so now.
- **Tests.** `ToolSessionTest >> testAClassWhoseClassSideOverridesNameIsEditedByItsDefinedName`
  (defined with the override and a method under a sources writer: the reply's name, the warning,
  no "no class named", the file's name and header, `code.classes` and `code.class` not retired,
  the export, a save, the class-side `name` saved again with its warning, the override removed,
  the class removed with `retiredReferences` 0; `nameOf:` of the class and its metaclass beside
  their own `name`), `testAnswersTheMethodsBoundToARetiredVersionApart` (a method and a
  class-side block naming the class; the removal's count and warning; the retired rows with the
  removed version; the definition's warning; a bound reference beside them; `limit`; a method
  saved again moved to the bound ones; a new version keeping them bound), the updated
  `testAnswersTheReferencesToAClassThroughItsBlocks` (a removed class's referrer answered under
  retired, `notFound` once none is left) and `testRemovesAClassWhichStaysListedRetired`;
  `PackageManagerTest >> testTheManagerGoesByTheDefinedNameOfAClassThatOverridesName` (the
  results, the records' className, `isRetired:`, `versionOf:`, `classNamesInPackage:`,
  `classNamed:`, a method change, a header edit, the removal; `nameOf:`'s refusals);
  `McpEndpointTest >> testClassReferencesShowsTheMethodsOfARemovedClassWithTheirFix` (over MCP:
  `remove_class`'s count, `define_class`'s warning on the removed class's base,
  `class_references`' retired list and text, a save again); `tests/journal.rs`'
  `a_class_whose_class_side_overrides_name_is_written_recovered_and_replayed_by_its_defined_name`
  (the file and warning, a crash recovered to the files with the class, the offered save
  replayed onto it, the override and the class removed, the journal's records naming the class).

**Departures and readings, each with its reason.**

1. *`corpus/PRIMITIVES.md`, not `corpus/Web-Server/PRIMITIVES.md`.* The brief names the latter;
   the kernel table's contract is the former, where `objectClassOf` is, and `interp.rs`' and
   `level0.rs`' contract tests read it.
2. *`Behavior class >> nameOf:` in Kernel-Objects*, beside `Behavior >> name`, rather than beside
   `SystemChange class >> classOf:`: every package that names classes loads after
   Kernel-Objects, and `Behavior nameOf: aClass` reads as what it answers. Its receiver is
   `Behavior`, a kernel class whose class side the tools never let an application change.
3. *The sweep reached past the brief's list* where the edit needed it: the in-image compiler (a
   save into the class was refused without it), `SystemDictionary >> classNamed:` (SourcesWriter
   finds the class to write by it) and `allClasses`, and the error texts of `Class` and `Behavior`
   that a tool's refusal carries. Instantiation errors and `printOn:` are left to the class's own
   `name`: they are the application's.
4. *The removal's count is always answered* (`retiredReferences`, 0 included): "how many methods
   refer to the class" has an answer when it is none. The references' retired keys come only when
   there are any, so that a reply without them is what it was.
5. *`code.defineClass` looked for retired references only when another linked class had the
   name*, to spare every ordinary definition the walk over every method. Since the review the walk
   is a primitive's and costs a few milliseconds, and every definition and new version looks.
6. *Corrected by the review (its m1).* These notes said first that the other reflective selectors
   decide no lookup by themselves and could stay. They do: a class-side `isClass ^ false` made
   every write answer `notFound`, `package ^ #'Kernel-Objects'` under a project wrote no file and
   refused every change as the kernel's, `class` and `instanceSide` sent saves and their records to
   another class and its file, and `comment` and `category` were written into the file. They are
   fixed by the same rule below; `superclass` and the rest of the reflective protocol are the known
   limit stated there.

**The review's fixes** (2026-11-25 09:5x to 10:3x; the integrator's review of 39ce6483).

- **m1, a class's own state.** Behavior's class side reads it without a message to the class:
  `classOf:` (the `objectClassOf` primitive of WS-MV3b, no new one), `isClass:` and `isMeta:`
  over it, `instanceSideOf:` and `classSideOf:` (a metaclass's messages are Metaclass's, the
  kernel's, so `soleInstance` sent to one is safe), and `packageOf:`, `categoryOf:`, `commentOf:`
  through three primitives whose receiver plays no part, `behaviorPackageOf`,
  `behaviorCategoryOf`, `behaviorCommentOf` (the class's PACKAGE, CATEGORY and COMMENT slots; no
  existing path reads them without a message to the class). The sweep, a commit of its own:
  where the tools sent a class `isClass`, `isMeta`, `class`, `instanceSide`, `package`,
  `category` or `comment` they ask those readers — ToolSession, SourcesWriter, PackageManager,
  SystemChange, MethodSave, MethodRemoval, SystemChangeNotifier, CodeAspect, CodeRegistry,
  `Class`'s checks, SystemDictionary (`classNamed:`, the boot's initialize, the bindings'
  announcements), McpEndpoint's targets and replays, ScopeAnalyser. The warning covers
  `ToolSession class >> ownStateSelectors`: `name`, `class`, `isClass`, `isMeta`,
  `instanceSide`, `package`, `category`, `comment` and `superclass`. Test: `ToolSessionTest >>
  testAClassSideOverrideOfItsOwnStateMisleadsNoTool`, the review's probes over eight overrides,
  without a project and under one.
- **The known limit, a follow-up** (stated exactly since the re-check's n6; closed by slice
  WS-K44, whose notes below say what remains). The tools read a class's name, class, kind, sides,
  package, category and comment without a message to it; every other message the tools sent a
  class was still sent to it, so a class-side override of any of them could mislead the tools as
  `name` did — the re-check confirmed a class-side `isValueClass ^ true` (`define_class` answered
  `refused` while the class was bound, `describe_class` raised) and a class-side
  `addSelector:withMethod:` (`save_method` reported success while nothing was installed and no
  file written), and `superclass`, `withAllSuperclasses`, `allInstanceVariableNames`,
  `subclasses`, `methodDictionary`, `includesSelector:`, `compiledMethodAt:`, `removeSelector:`,
  `instanceVariableNames`, `classVariableNames`, `classSideDeclarations`, `instanceShape` and
  `protocolOf:` were the others listed. Slice WS-K44 reads and changes all of them without a
  message to the class.
- **n1, the walk.** The primitive `methodsHoldingBindingsNamed` (`Behavior class >>
  methodsHoldingBindingsNamed: aSymbol`) walks the class table's method dictionaries and literal
  frames, nested blocks included, and answers the methods holding a global binding of a key as
  behavior, selector, binding triples; it allocates nothing before its answer, so no safepoint
  comes in it and every dictionary is read in one published version, and it copies nothing.
  `code.references` and `code.removeClass`'s count take it: two walks in 20 ms in a release
  build, where the Smalltalk walk over copies of every method dictionary and frame took 866 ms.
- **n2.** The retired rows are paged by the same `from` and `limit` as the methods.
- **n3.** One method's texts are singular ("1 method refers … whose binding its compiled code
  keeps … save it again"); the name warning names the defined name once ("the class may answer
  another name than Tag, the name it was defined under").
- **n4, the page.** The browser's Class references shows the retired rows after the methods,
  marked retired (*bound to a removed Foo*), the answer's `retiredText` as the list's note; More
  and the list's keys go over both lists (`web/mt-browser.js`, `WebAssets` regenerated).
- **m2.** `docs/use/web-tools.md` says what `code.references`, `code.removeClass`, `code.defineClass`
  and `code.save` answer now.
- **m3.** `tests/journal.rs`' test passes its workspace's handle to every call instead of
  `Mcp::workspace`, which probed it with `list_packages` (about 20 s each on the debug binary):
  18 s, where it took 115 s.
- **Found on the way.** `Behavior isClass:` answers true for a metaclass, as `Behavior >> isClass`
  does (the inspector told a metaclass an identity object), and the sweep's tidying had dropped
  the parentheses of `(Behavior isClass: bound)` before a keyword message on the next line in
  PackageManager's refusal of a bound name; both fixed in a commit of their own.
- **The re-check's n5** (11:1x). `methodsHoldingBindingsNamed` walked the whole class table and
  so handed an evaluation the class an abandoned definition leaves there — neither bound nor
  linked, `Smalltalk classNamed:` nil —, which the evaluation could then instantiate and run;
  likewise, plausibly, a class another writer is still defining. The primitive itself now skips a
  behavior whose class is not linked (the root, or held by its superclass's SUBCLASSES:
  `classBind` links and binds in one publication, and neither a removal nor a new version
  unlinks, so linked is what the image's paths reach), asked once a method of it matched. Test:
  `ToolSessionTest >> testAnAbandonedDefinitionIsNeverAnsweredByTheReferencesWalk`, the
  reviewer's probe, under both executors.
- **Checks after the fixes** (targeted, the Mac): Mcp-Server, Web-Tools, Web-Server and
  Kernel-Tests under both executors (1397 tests: 1380 passed, 17 skipped, each); the image suite
  on a fresh image (2071 tests: 1941 passed, 130 skipped); `tests/mcp.rs` (18) and
  `tests/journal.rs` (8); the primitive table's, the contract's and mt-tx's registry tests;
  clippy for mt-interp, mt-tx and manytalk's targets, rustdoc for mt-interp and mt-tx; `lint
  corpus`; `web/embed.py --check`; the browser legs `--edit` and `--menus`; `test_browser_check`;
  `docs_check.py`, `cli_doc_check.py` and `plugin_check`.

**Checks** (targeted, the Mac), before the review: Mcp-Server, Web-Tools, Web-Server and
Kernel-Tests under both executors (1396 tests: 1379 passed, 17 skipped, each); the image suite once
on a fresh image (2070 tests: 1940 passed, 130 skipped); mt-interp's primitive table and contract
tests and mt-tx's registry test; `manytalk`'s `tests/mcp.rs` (18) and `tests/journal.rs` (8, the
new one about 115 s on the debug binary); clippy for mt-interp, mt-tx and manytalk's targets and rustdoc for
mt-interp and mt-tx; `manytalk lint corpus`; the browser legs `--edit` and `--menus`;
`docs_check.py`, `cli_doc_check.py`, and `plugin_check --write` (the tools reference and the
evals' table regenerated) and its check.

## Implementation notes of slice WS-K44 (2026-11-25)

Slice WS-K43's known limit: the tools read a class's name, class, kind, sides, package, category
and comment without a message to it, and sent it every other message, so that a class-side
override of `isValueClass`, `addSelector:withMethod:`, `superclass` and the rest of the reflective
protocol could mislead them. No decision of the administrator was needed; overriding stays legal
(D6). Begun 2026-11-25 20:38 on main 36b353d3; these notes 21:2x.

**The design** (in the slice's `progress.md` before the build, 20:47). The brief offered three
forms; the slice took the third, named readers and writers over generic primitives:

- *A reader per selector*, as K43 did, would add some fifteen rows, each a copy of an instance-side
  row's code reading the class from an argument.
- *A mirror* (`Behavior mirrorOf:` answering an object of the kernel's) would allocate per read,
  add a kernel class, and its methods would still need primitives that take the class as an
  argument; K43's readers are class-side messages of `Behavior` already.
- *Generic rows*: `behaviorReadOf` and `behaviorModifyOf` each run an existing instance-side row's
  own function, unchanged, on the class the `Behavior class` method passes as its first argument.
  The method's receiver slot is taken out of the stack — kept in the interpreter's scratch, a
  root, meanwhile — so that the stack is exactly a direct send's, the class in the receiver's
  place: the row's checks, its refusals and signals (which truncate to the receiver's slot), its
  native frames (`methodDictionary`'s snapshot builder) and its world stops are the row's own; on
  a failure the slot is put back and the method's body runs with its arguments
  (`mt_interp::primitives::objects::on_argument`). Which row runs is the declaring method's
  selector's (`READ_OF`, `MODIFY_OF`), as `integerArithmetic` goes by its selector: no Symbol
  argument, one send less, and the reader is itself the primitive method.

Two rows, not one, since their effects differ: `behaviorReadOf` is an immutable read
(transactional) and a Level 0 guard as K43's rows are — its rows' own speculative columns are
their sends', and a column of its own could dispatch to them once a measurement asks for it —;
`behaviorModifyOf` is a reflective modification (forbidden in a transaction), a code-modification
primitive of `manytalk lint` declared in Behavior's class definition alone, and its methods are
private ones, so that `code_change_permitted` applies to them as to the instance side's. Both are
last in the kernel table, after `methodsHoldingBindingsNamed`, so that no other index moves:
mt-tx's registry counts 287 (157 transactional, 88 forbidden); WS-MV6 may append one too, and the
integrator renumbers at the merge — these two rows are this slice's.

**What was built.**

- **The readers** (Kernel-Objects, `Behavior class`): `superclassOf:` (the row
  `behaviorSuperclass`), `subclassesOf:` (`behaviorSubclasses`), `instanceVariableNamesOf:`
  (`behaviorInstVarNames`), `instanceShapeOf:` (`behaviorInstanceShape`), `classVariableNamesOf:`
  (`classVariableNames`), `classSideDeclarationsOf:` (`classSideDeclarations`),
  `classVariableBindingOf:at:` (`globalBinding`), `valueDescriptorOf:` (`valueDescriptor`),
  `methodDictionaryOf:` (`behaviorMethodDictionary`, one published version) and `methodOf:at:`
  (`behaviorMethodAt`, nil when absent); and composites over them: `withAllSuperclassesOf:`,
  `allInstanceVariableNamesOf:`, `allSubclassesOf:`, `withAllSubclassesOf:`, `selectorsOf:`,
  `includesSelector:in:`, `lookupSelector:in:`, `isValueClass:` (the chain holds `ValueObject`, as
  the instance side answers), `protocolOfMethod:`, `protocolsOf:` and `selectorsIn:protocol:`.
- **The writers.** `privateIn:addSelector:withMethod:` (`behaviorInstallMethod`),
  `privateIn:removeSelector:` (`behaviorRemoveSelector`), `privateSealDefined:` (`classSeal`),
  `privateBind:` (`classBind`), `privateIn:update:` (`classUpdate`) and, beyond the brief's list,
  `privateSealClassSideOf:` (`bindingsSeal`, the boot's seal of every class side), each with the
  instance side's fallback body. System's `Behavior class >> in:addSelector:withMethod:` and
  `in:removeSelector:` are the bodies `primAddSelector:withMethod:` and `primRemoveSelector:`
  had — the conflict check, the replaced method, the epoch, the private install, the
  announcement — over the readers, and those two instance-side methods now call them: one
  install point, so a change is checked, announced and recorded exactly once whichever selector
  reached it.
- **The sweep**, in commits of its own (a95b7e73, 4e45d6d4), over the places K43 swept: every send
  of the protocol to a class in PackageManager (the classifier: `kindOf:`, `superclassNameOf:`,
  `instanceVariablesOf:`, the descriptor's fields, key, constraints and domain, `declaredRulesOf:`,
  `declarationsOf:`, the class-side state, the shape, `liveSubclassNamesOf:`, `hasSourcesOf:`; the
  sources; the selector index; the journal's prior states and `stateTextOf:`; a save's and a
  removal's install; the header change in place; a definition's and a new version's installs,
  seal and bind), ToolSession with the browser tab's `code.*` operations (the classes' tree, the
  summary, the header and its type, the class-side entries, `code.protocols`, `code.source`, the
  kernel's refusals under a project, the export's and the files' methods — `methodsOf:`, one
  snapshot —, the generated method's checks, the inspector's slots and descriptor, test.run's
  `TestCase` check), McpEndpoint (the recovery's reinstall and removal, the bases' method state),
  SystemChangeNotifier (`isImageMethod:side:selector:`), CodeAspect (the methods' lists),
  SystemDictionary (`classNamed:`, `allClasses`, the boot's class walks and seal), Behavior's own
  `isCodeModifyingCaller:` (its `instanceSide` send), and the in-image compiler: ScopeAnalyser's
  chain, its instance and class variables and declarations, BoundaryRules' walks and method reads,
  the Recompiler's groups (with `packageOf:`), method dictionaries and class-variable bindings
  (`respondsTo:` no longer asked). McpTools, SourcesWriter, SystemChange, CodeRegistry and the
  journal send the class none of these.
- **The warning.** `ToolSession class >> ownStateSelectors` names the 44 selectors the tools no
  longer send a class — K43's eight, and the chain, subclasses, method dictionary, selectors,
  methods and protocols, variables, declarations, shape, value kind and descriptor, the installs,
  the removals and a definition's private steps — and `overrideWarningFor:selector:` says, for
  every one, that only the application's own code sees the override; the guide, the workflow
  skill and `docs/use/web-tools.md` say so.
- **Tests.** `ToolSessionTest`'s table, `reflectiveOverrides`: 32 class-side overrides, each a lie
  (`superclass ^ ToolSessionEditFixture`, `subclasses ^ { ToolSessionEditFixture }`,
  `instanceShape ^ #bytes`, `isValueClass ^ true` …) or a swallowed change
  (`addSelector: aSymbol withMethod: aMethod ^ self`, `privateBind ^ self`, `privateUpdate:` …),
  two rows a test without a project and under one (`testAClassSideOverrideOfTheTableMisleadsNoTool1`
  to `16` and `…UnderAProject1` to `16`, `assertNoToolFollows:underAProject:`): defined, its file
  written with its own header, described (`code.class`), listed (`code.classes`), browsed
  (`code.protocols` of both sides, `code.source`), inspected (`inspect.fields` of an instance),
  saved on both sides into the class and its metaclass and their file, the journal's prior states
  of the class and of a method read from the class's own state, the method removed as a replay
  removes it (expecting that prior state), defined again (its comment, in place), given a new
  version (an instance variable more; the old version's methods recompiled), removed.
  `testTheMetaclassOfAClassWithOverridesIsReadAndChangedAsItsOwn`, the metaclass's side: a message
  to a metaclass is Metaclass's, so seven class-side overrides at once mislead none, the readers
  answer for the metaclass what its own messages answer, class-side saves and removals land in
  it, and the overrides are removed one by one. `McpEndpointTest`'s two named cases of K43's
  re-check: `testAClassSideIsValueClassOverrideIsDefinedAndDescribedAsWhatItIs` and
  `testAClassSideAddSelectorOverrideKeepsNoSaveFromBeingMade`. `tests/journal.rs`'
  `a_class_whose_class_side_overrides_its_reflective_protocol_is_written_recovered_and_replayed`:
  one class with eight overrides, defined, described, saved, crashed and recovered to its files,
  the offered save replayed, a new version, the swallowing `removeSelector:` removed, the class
  removed, the journal's records naming it.

**What remains** — what still follows a class's own answer, stated exactly:

- the class-side `initialize` and `initializeDeclaredBindings`, which a definition, a new version
  and the boot send the class: its own code, by design;
- SUnit's protocol in `test.run`/`run_tests`: a test class's `isAbstract`, and the runner's
  `TestCase allSubclasses`, `testSelectors` and `suite` — SUnit's override points, followed as
  SUnit means them;
- the rest of the object protocol every object answers, sent to classes as to any object:
  `identityHash` (an IdentityDictionary's key, the manager's `versions`, and the retired versions'
  handles), `printString` and `printOn:` (the inspector's and an error's text of a class),
  `respondsTo:` — never warned of. `isNil`, `notNil`, `ifNil:`, `ifNotNil:`, `isKindOf:` and
  `isMemberOf:` are no longer among them since the re-check (m2): the tools' nil and kind tests of
  a class are `== nil`, `~~ nil` and `Behavior isClass:`. `=` and `hash` are no longer among them
  since the review (M1): the tools compare classes by identity
  (`==`, a special selector no class overrides), so a class-side `= anObject ^ true`, which made
  `Behavior isValueClass:` answer true — `define_class` answered kind `abstract`, `describe_class`
  and the written file said `#kind : #abstract` without the `#instVars`, and a rebuild from the
  files lost the slot — and made `test.run` take any class for a TestCase, misleads none of them;
  both are rows of the table, and neither is warned of;
- `primBind`, `primUpdate:` and `primDefine:`, the announcing forms an application's own code
  calls, which no tool sends;
- Behavior's instance-side walks (`withAllSuperclasses`, `allInstanceVariableNames`,
  `inheritsFrom:`, `lookupSelector:` …) stay message-based on purpose: what an application's
  `withAllSuperclasses` answers its own code is its business (D6); the tools take the class-side
  readers.

No path of the tools, the classifier, the change records, the journal, the files, the in-image
compiler or the boot follows an override of a selector of `ownStateSelectors`.

**Departures and readings, each with its reason.**

1. *Two generic rows, not one*: their effect categories, transaction classes, Level 0 classes and
   the lint's code-modification list differ, and one row would have taken the more permissive.
2. *The stack rearranged rather than the rows rewritten*: refactoring every instance-side row to
   read its class from an argument position would have touched each, the install's world-stop
   loop among them; running them unchanged keeps one implementation of each check.
3. *Beyond the brief's list*: `privateSealClassSideOf:` (the boot seals every class side by a
   message to it, so a project's class could have stayed unsealed), `valueDescriptorOf:` and
   `classVariableBindingOf:at:` (the classifier's and the Recompiler's), the protocols, `selectors`
   and `lookupSelector:` (code.protocols, the export, the kernel's refusals), and test.run's
   `inheritsFrom: TestCase`, read along `withAllSuperclassesOf:`.
4. *The table two rows a test.* One case costs some 0.4 s and a dozen manager round trips, and
   every case leaves two retired classes linked, which the later walks visit; a test of six rows
   ran out of the runner's step budget (200 million steps), one of three did late in the package.
   So the table is 32 tests of two rows, without a project and under one, each well inside the
   budget and the parallel executor's 10 s whatever the suite defined before it.
5. *The table's bite.* Run against the tree before the sweep (1c68bdf7's corpus with the new tests
   and warning), 25 of the 32 rows fail; the other seven — `allSubclasses`, `withAllSubclasses`,
   `lookupSelector:`, `classVariableBindingAt:`, `valueDescriptor`, `privateRemoveSelector:`,
   `privateSealClassSide` — reach no path the case exercises on an identity class without
   subclasses (the boot, a value class, a superclass's lookup), and they guard the sweep's reads
   there. The two named MCP tests fail before the sweep as the re-check found.
6. *The warning uniform.* K43's `name` text ("may answer another name than …") and its
   `superclass` text (the known limit) give way to the one sentence the brief asks for; K43's name
   test takes the new wording.

**Checks** (targeted, the Mac): Mcp-Server, Web-Tools, Web-Server, Kernel-Tests and
Kernel-Compiler-Tests under both executors (1614 tests: 1597 passed, 17 skipped, each); the image
suite once on a fresh image (2119 tests: 1989 passed, 130 skipped); `Conformance-LevelZero` under
`--level0` (82: 48 passed, 34 skipped) and `--level0=broad` (82 passed), each under both
executors; `cargo test -p mt-interp` and mt-tx's registry test; `manytalk`'s `tests/journal.rs`
(10, the new one about 25 s on the debug binary) and `tests/mcp.rs` (18); the primitive table's,
the contract's and lint's unit tests; clippy for mt-interp, mt-tx and manytalk's targets, rustdoc
for mt-interp and mt-tx; `manytalk lint corpus`; the browser legs `--edit` and `--menus`;
`docs_check.py`, `cli_doc_check.py` and `plugin_check` (all ten checks).

### After the review (2026-11-25 23:24)

The integrator's review of 24237585: merge after fixes.

- **M1, a regression.** `Behavior class >> isValueClass:` and `test.run`'s check of a test class
  took the chain with `includes:`, which sends `=` to each class, where main went by `==`
  (`includesBehavior:`, `inheritsFrom:`); a class-side `= anObject ^ true` made an identity class
  an abstract value class to the tools and its file. Both compare by identity now
  (`anySatisfy: [ :each | each == ValueObject ]`, `== TestCase`), and the sweep's other tests of
  a class went the same way: the readers' chain walks end at `== nil` (`withAllSuperclassesOf:`,
  `lookupSelector:in:`; `isNil` is a message), the superclass's nil test in the header, the
  summary, the classifier and the kernel's refusals (`ToolSession >> superclassOf:then:else:`,
  `PackageManager class >> superclassNameOf:`), `test.run`'s `class ~~ nil`. `=` and `hash` are
  the table's rows 33 and 34 (`testAClassSideOverrideOfTheTableMisleadsNoTool17` and its project
  twin), without a warning, which the case asserts for every row as `ownStateSelectors` says; the
  `=` row fails on 24237585 ("got … 'abstract'").
- **n1.** `corpus/PRIMITIVES.md`'s `behaviorModifyOf` row names `privateSealClassSideOf:`
  `bindingsSeal`.
- **n2.** A row that is a class's alone — `classVariableNamesOf:`, `classSideDeclarationsOf:`,
  `classVariableBindingOf:at:`, `valueDescriptorOf:`, and the writers `privateSealDefined:`,
  `privateBind:`, `privateIn:update:`, `privateSealClassSideOf:` — refuses a metaclass, as a send
  to it would (`OfRow`'s third field, `Interpreter::is_class_object`); `privateBind:`'s and
  `privateIn:update:`'s bodies refuse it with InvalidArgument instead of sending it `primBind`.
- **n3.** `behaviorReadOf` is a managed read, the broadest of its rows' categories
  (`behaviorSubclasses`, `behaviorMethodDictionary`, `behaviorMethodAt`); the transaction class
  and the registry's counts are unchanged, and it stays a Level 0 guard.
- **n4.** The receiver slot is put back whenever the row leaves its operands in place for the send
  to go on with them: a failure, a park, and now a control step that truncated nothing — broader
  Level 0's barrier inside a primitive (`fault`), whose chain issues the send again (the stack at
  its direct height with the class in the receiver's slot); a return, a pushed frame and a signal
  (which truncated) keep it out.

**Checks after the fixes** (the Mac): Mcp-Server, Web-Tools, Web-Server, Kernel-Tests and
Kernel-Compiler-Tests under both executors (1616 tests: 1599 passed, 17 skipped, each); the image
suite on a fresh image (2121 tests: 1991 passed, 130 skipped); `Conformance-LevelZero` under
`--level0` (48 passed, 34 skipped) and `--level0=broad` (82 passed), each under both executors;
`cargo test -p mt-interp` with the contract tests and mt-tx's registry test; clippy for
mt-interp, mt-tx and manytalk's targets and rustdoc for mt-interp and mt-tx; `lint corpus`;
`docs_check.py`.

### After the re-check (2026-11-25 23:5x)

The re-check passed (merged into the batch branch); its m2, pre-existing before the slice: three
object-protocol overrides still broke the tools — a class-side `isNil ^ true` wrote no file
(SourcesWriter's `sync:…`), `notNil ^ false` made a save `notFound` (the manager's and the
session's `boundClassNamed:`), `isKindOf: aClass ^ false` made a save fail to compile
(MethodCompiler's argument check). The tools' nil tests of a class or metaclass — a looked-up
class, a bound global, a behavior, a superclass, an old version — are `== nil` and `~~ nil` now
(`==` and `~~` are special selectors no class overrides), in ToolSession, SourcesWriter,
McpEndpoint, McpTools, PackageManager, SystemChangeNotifier, SystemChange, CodeAspect (the bound
class's package, through a literal block's `value:` instead of `ifNotNil:`), SystemDictionary,
`Class >> primBind`, ScopeAnalyser and `Behavior class >> isCodeModifyingCaller:`; MethodCompiler
asks `Behavior isClass:`. Behavior's instance-side walks keep their messages, the application's
own. The table's rows 35 to 40 are `isNil`, `notNil`, `ifNil:`, `ifNotNil:`, `isKindOf:` and
`isMemberOf:` (`testAClassSideOverrideOfTheTableMisleadsNoTool18` to `20` and their project
twins), none warned of; "what remains" says what of the object protocol is left.

**Checks after the re-check** (the Mac): Mcp-Server, Web-Tools, Web-Server, Kernel-Tests and
Kernel-Compiler-Tests under both executors (1622 tests: 1605 passed, 17 skipped, each); the image
suite on a fresh image (2127 tests: 1997 passed, 130 skipped); `docs_check.py`.

### After the release gate (2026-11-26 02:56; slice WS-K44b)

0.6.0's Windows release gate failed its step 6: the quickstart's `manytalk test` and `test
--parallel` lines each passed their 60 s. WS-SL1's bounded look found the suite twice as long as
before the slice (79.5 s to 156.7 s on the quiet Mac), 71 s of it the table's 40 tests: 80 whole
lives of a class of about 0.6 s each, and the 20 under a project growing in run order from 1.45 s
to 3.25 s, since each case defined its class in the real package Web-Tools and left two retired
versions linked there (C.5: retired classes stay linked), which `code.classes` of Web-Tools then
listed (39 ms a call, then 120).

- **Every case in a scratch package.** A full row, with a project or without, defines a scratch
  package of its own and removes it with its class; the short check's rows of one test share one
  package (below); nothing piles up in Web-Tools.
- **Six rows in full, the rest briefly.** `fullOverrides` — `name`, `superclass`, `isValueClass`,
  `addSelector:withMethod:`, `=` and `isNil`, one of each kind of what misled the tools — go
  through a class's whole life as before, two rows a test, without a project and under one
  (`testAClassSideOverrideOfTheTableMisleadsNoTool1` to `3` and `…UnderAProject1` to `3`). The
  other 35 rows take the short check under a project, which runs every path a session without
  one runs and the kernel's refusals besides
  (`testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject1` to `6`,
  `assertNoToolFollowsBriefly:in:package:files:`): defined with a method, its file's
  header its own (no `fake`, `#type` or `#kind`), warned of as `ownStateSelectors` says, described,
  taken through the step where its row misled the tools before the slice (`briefStepsOf:`: the
  protocols, an inspection, a method's removal, a header defined again), a method saved and
  written, the class removed through the manager. 12 tests where there were 40: 11.9 s under the
  reference executor and 11.9 s under the parallel one.
- **The rows still fail where they did.** Run against the corpus before the sweep (1c68bdf7, with
  the tests and the warning's text), every row fails that failed before — `superclass`,
  `isValueClass`, `addSelector:withMethod:`, `isNil` in full; `withAllSuperclasses`,
  `allInstanceVariableNames`, `subclasses`, `methodDictionary`, `selectors`, `includesSelector:`
  (through the removal step, which asks it), `compiledMethodAt:` with and without `ifAbsent:`,
  the protocols' three, the variables' three, `instanceShape`, the two other installs and
  removals, `privateSealDefined`, `privateBind`, `privateUpdate:`, `notNil` and `isKindOf:` in
  brief —, and those that passed before pass (`name`, which slice WS-K43 had fixed, `=`, which
  only the slice's own sweep broke, `allSubclasses`, `withAllSubclasses`, `lookupSelector:`,
  `classVariableBindingAt:`, `valueDescriptor`, `privateRemoveSelector:`, `privateSealClassSide`,
  `hash`, `ifNil:`, `ifNotNil:`, `isMemberOf:`).
- **The suite** on the Mac (this run's load: about 1.1 times WS-SL1's quiet figures): 174.9 s
  under the reference executor and 175.7 s under the parallel one on main e4f05b34, 103.4 s and
  112.9 s with the change (2 139 tests then, 2 111 now).
- **The quickstart's limit.** `tools/quickstart_check.py` gives a test line (`manytalk test`, any
  options) 300 s (`TEST_LIMIT`), the build 600 s and every other line 60 s as before: the suite's
  about 105 to 115 s on the release machine are some 130 to 140 s on Windows at 0.5.0's ratio of
  about 1.24, and twice that is the margin, for a slower clone's first runs and the suite's growth.
  Step 6's own limit of 1 800 s still holds the build's 600 s, the two test lines' 600 s and the
  other lines'. The README's quickstart says the suite takes about two minutes, not seconds.
- **The gate's printf.** `scripts/release-gate.sh`'s summary name formats the step's start with
  `%016.3f` under `LC_ALL=C`, since a locale whose decimal separator is a comma printed "invalid
  number" there on Windows.

Checks (the Mac): Mcp-Server, Web-Tools, Web-Server, Kernel-Tests and Kernel-Compiler-Tests under
both executors (1606 tests: 1589 passed, 17 skipped, each); the image suite under both executors
(2111 tests: 1981 passed, 130 skipped); `tools/tests/test_release_gate.py` (22) and
`test_quickstart_check.py` (19, one skipped); `docs_check.py`.

## Implementation notes of slice WS-MV6 (2026-11-25)

The audit of WS-MV3b's second review (its eleven groups), D143's follow-up list, WS-MV7's point 5
and WS-K42's "Why no new route", hardened as far as the readings showed it worth it (D143). Begun
2026-11-25 20:38 on main 36b353d3; these notes 21:36. No decision of the administrator was needed:
nothing a user sees or may do changed but texts in the place of objects that were no Strings. The
probes, before and after, ran on throw-away servers (`serve --port 0`) and `manytalk run`, the
before on main's binary and image; their scripts are outside the repository, and each group's is a
corpus test too.

**The root, found on the way.** C.5's turn re-dispatches any selector to the behaviour (ADR-017
C.5), so whoever holds a service's reference — the notifier's, `PackageManager`'s and the
Transcript's are class variables, which reflection reads, and the journal's recorder is
`ChangeJournal recorder` — could send it a private method (`remember:at:` made the image's method
the evaluation's; `applyMethodSave:` installed with no check), `instVarAt:put:`, or an `Object`
method that sends its argument a message, running a program's code in the service's turn, where it
walks `thisContext` to the service's state and changes code as nobody (a turn binds no writer, so
the install point checks nothing). Closed for every service a program can reach, as ADR-017's
amendment of this slice records: `ActorMessage >> runOn:` asks the target `acceptsActorMessage:`
with the turn's selector (the new primitive `actorMessageSelector`) and fails the turn before any
of its methods runs; `Object` answers true, and the notifier, `PackageManager`,
`TranscriptService`, `McpJournal`, `HttpServer` and `SourcesWriter` answer their protocol alone
(`serviceProtocol`, `listenerProtocol`, `writerProtocol`). Then each protocol method takes its
arguments as plain data told by class (`SystemChange class >> isPlainData:`, `plain:ifNot:`,
`plainText:what:`, `Behavior classOf:`), so that no object of a program's own class runs a method
of its class there. Arguments are plain read-only or not: a request's argument crosses as a copy.

**By group.**

1. *The routes that claim the image's code* (D143's re-check, phases J and K) — closed. `notify:`
   takes a record from a workspace's evaluation only from the kernel's announcing methods, compared
   by identity with the methods installed there (`SystemChangeNotifier class >> announcingMethods`,
   `isAnnouncingCaller:`), else `CodeChangeConflict`; in the service's turn a workspace's
   evaluation's record — of any kind, through any announcing method or sent directly — takes no
   empty entry of image code that exists unless the install point found the target absent when it
   checked the change (`remember:at:kind:`, `noteAbsent:`, `takeAbsent:`; corrected after the
   review, M1), so that only what the evaluation added is its own; the application's packages are named once in a run of
   the image (the host's setups name them first, nil without a project; a later naming is refused,
   `CodeChangeConflict` on the class side) — and `restoreWriters:`, the same kind of claim, names
   no writer of the image's code. Tests: `SystemChangeNotifierTest >>
   testAnEvaluationClaimsNoImageCodeByARecord`. Probes `phase_j` (method, klass, service) and
   `phase_k`: before, each made `McpEndpoint >> othersOf:for:` the evaluation's and the patch and
   the repeated save went through; after, `notify:` is refused, the service's naming answers false,
   the patch is refused as the image's own code and the save asks; the control — the tab's save,
   the application's method under `--project` — unchanged.
2. and 3. *Direct requests to the notifier's service* — closed, **the choice (A)**: the protocol
   and plain data in the service's turn. (B), a service refusing requests from no caller of its
   own, needs to know a message's sender in the turn, which ADR-017's messages do not carry (a
   trace pid alone; a sending class would be a runtime layout change) — and a façade's check in the
   caller's process is the caller's own code. The protocol (`serviceProtocol`) takes the class
   side's selectors alone; `lastWriterOf:side:selector:`, `lastWritersOfName:methods:`,
   `lastChangeOf:side:selector:`, `changesSince:`, `isImageMethod:…`, `isImageName:`,
   `writerNameOf:`, `isSameWriter:as:`, `client:ofSession:`, `restoreWriters:`, the registry's
   requests (`plainDependent:ifNot:`) and the subscriptions (`isPlainSubscriber:`;
   `ServiceSubscribers class >> isSubscriber:` tells by class now) take Symbols, texts, Integers,
   `CodeAspect`s and dependents of plain fields, references told by class, and answer nothing for
   anything else. `client:ofSession:` and `restoreWriters:` were safe by their first-naming and
   no-known-writer rules already; now they run nothing of their arguments and name no image code.
   Test: `testTheServiceTakesItsProtocolAndPlainDataAlone`. Probe `g3_notifier`: before,
   `instVarAt:` answered the slot, `remember:at:` made `McpEndpoint >> othersOf:for:` 'workspace
   w1''s, `initialize` wiped the writers, `changesSince:` and `subscribe:` ran the program's
   `isInteger` and `isKindOf:` in the service's turn ('a SystemChangeNotifier(3 published)' seen
   there), the second naming of the packages was taken; after, each is refused or runs nothing,
   the control (`latestSeq`) unchanged.
4. *Results printed over MCP* — closed. `ToolSession >> describe:printLimit:` answers the print
   string as a String told by class, or 'the result's printString answered a Foo, not a String';
   `failureText:` so for `messageText` and `description`; the class names come from `Behavior
   classOf:`; the evaluator's reply is a String told by class (`ToolEvaluator >> answer:`), and so
   is what the endpoint takes from a workspace's outbox (`takeReply:from:`) and its transcript and
   change queues. Test: `McpEndpointTest >>
   testWhatCrossesBackIsAStringAndTheInspectorRunsAsTheEvaluation`. Probe `g45_text print`: before,
   the program's `isKindOf:`, run by the JSON writer after the evaluation (no writer bound), patched
   `McpEndpoint >> othersOf:for:` and the repeated save applied unasked; after, the reply says what
   printString answered and the save asks.
5. *A tab's own process* (printing and the inspector) — closed for the printing: what crosses into
   a front process is a String told by class (`answerTextOf:`), and every request an evaluator
   takes runs as its session's evaluation (`ToolEvaluator >> answer:` under `asEvaluationDo:`), so
   that the inspector's `printString`, `hash` and reads of an object an evaluation left run as that
   evaluation — a workspace's checked at the install point. Before, they ran as nobody: probe
   `g45_text inspect` — an object whose `printOn:` patched the endpoint, inspected with `inspect`,
   made the repeated save go through unasked; after, the patch is refused and the save asks.
   Group 5's sends to classes are WS-K44's.
6. *The Transcript* — closed. `TranscriptStream >> nextPutAll:` takes `asString`'s answer as a
   String told by class or a text saying what it was (`plainText:`); the service's `textOf:`,
   `subscribe:`, `actorFailure:` and its report's line tell by class; its protocol alone. Probe
   (`g_runs`): before, the program's `isKindOf:` ran in the Transcript's turn and its `write:`
   failed there; after, the text says 'the transcript text answered a …'.
7. *The listener's requests* — closed: its protocol alone (`listenerProtocol`), and pids, session
   numbers, approval numbers, decisions and kinds told by class, queues told by class
   (`isPlainQueue:`), the board's records (`ApprovalBoard >> isPlainRecord:size:`) and the
   activity's records plain data; the presented id a String told by class (`sessionPresenting:`),
   so that an answer and a revocation still come from a live tab alone. The listener's reference
   is held by the endpoint, the tabs' sessions, the connection tasks and the host's setup, none of
   which runs an evaluation's code since 4, 5 and 11. Probe: before, the board's `asked:` and the
   listener's `answerApproval:…presenting:` ran the program's `at:` and `isKindOf:`; after,
   nothing ran.
8. *The sources writer's requests* — closed: its protocol alone (`writerProtocol`), names,
   sources, categories, paths and targets plain data (`isPlain:`), a warning answered otherwise.
   Probe: before, `syncPackage:` ran the program's `asString` with the file authority; after, it
   wrote nothing and said so.
9. *The journal's recorder* — closed: `ChangeJournal record:` takes an entry of its own class whose
   fields are plain data (`ChangeJournalEntry class >> isPlainEntry:`; its change a
   `PackageManager` change of plain fields or a `SystemChange` of plain data), the recorder checks
   again in its turn and takes its protocol alone, and the recorder itself is told by class
   (`install:`, `record:`, `settle`: an object answering `isKindOf:` ran in every recording
   process — `PackageManager`'s turn, the endpoint's). Probe: before, an entry of a program's
   subclass was recorded; after, `InvalidArgument`, nothing recorded.
10. *`PackageManager apply:` of a program's change object* — closed: only the manager's own seven
    change classes, every field plain (`PackageManager class >> isPlainChange:`), in the caller's
    process and again in the turn, which also takes a `classify:` definition of plain parts alone
    (`isPlainDefinition:`) and plain names for its queries. Probe: before, the program's
    `applyIn:` ran in the manager's turn ('PackageManager ran applyIn:'), and a direct
    `applyMethodSave:` installed `Object >> mv6probe` past every check; after, `InvalidArgument`
    and the protocol's refusal.
11. *The endpoint's workspaces' bookkeeping* — closed: the replies (as 4), the actors kept
    (`keepIfActor:`, `takeSharedActors`, `shareActor:` tell `ActorReference` and `ActorControl` by
    class), and — found on the way — the evaluator's origin, which it read from the control cell's
    fourth cell at every call, a cell its evaluations can write: read once and kept, so that a
    later write names no other workspace (`ToolSession >> origin`).

*The residue of `privateSpawn:spec:`* — closed, **the choice (a)**: the actor takes its spawner's
writer. The `actorSpawn` primitive spawns only for `Actor`'s own methods (and the build's load
step), and `privateSpawn:spec:`'s body spawns through `spawn:with:` otherwise, whose carrier the
actor runs under; `spawn:with:` tells the class with `Behavior isClass:` (a class side that
answered `isClass` false took its actor past the carrier). (b), refusing an install with no writer
where a writer is expected, would need to tell where one is expected: the load step and a
recovery's reinstall install with none, PackageManager's and the sessions' turns bind theirs from
none, and a writerless actor binds any writer it likes, since the binding's guard holds only
inside a workspace's evaluation. Probe `phase_i`: before, the actor's writer was nil and its
install replaced the tab's version; after, it carries 'evaluation in workspace w…' and the install
is refused; McpEndpointTest's actor test asserts it.

**What stays** (D143's reading: guards against mistakes; each needs the sender's identity or a
language rule, D143's option (b); the administrator kept it a stated limit, D149):

- A message of a service's own protocol sent past its class side, with plain words its sender
  writes into it: a `changed:` record naming a writer that is not a workspace's evaluation —
  another writer's word, or none —, which the notifier takes as the record says;
  `PackageManager`'s tools forms naming a tool's writer, which apply as the tools' (the gate and
  the install point's evaluation check do not see them); the registry's `releaseDependent:` of
  another owner. It takes `classVarNamed: 'Service'`, a deliberate reach. A record naming the
  sender's own workspace's evaluation claims no image code (group 1); one naming `'tools'`, `mcp`,
  a recovery or no writer, built with `basicNew … complete` and sent to `changed:`, makes the
  image's own code replaceable without an approval (the re-check's n3, probe `r1_claim`'s tools
  and none forms: patched).
- A method an evaluation adds to a class whose methods the kernel trusts by their class: the
  code-modifying classes, `DynamicBinding`, `Actor class` (WS-MV1's and WS-MV3b's residue).
  `notify:`'s check is by the listed methods' identity and leaves no such residue.
- An object a browser tab prints — its inspector, its evaluation — runs as the tab, the user's
  writer; and a workspace's evaluation may still `ChangeJournal install:` another recorder (a test
  run's hygiene restores one), which loses journal lines but runs nothing.

**For the administrator**: should the services also take their protocol only from their own class
side? (A) Leave the residue above as the stated limit — the recommendation, within D143. (B) Give
each actor message its sending class (a runtime layout change, ADR-005 and ADR-017 amended), so
that a service refuses a request no method of its class side sent, about S to M. *Decided
2026-11-25: (A), D149.*

**For the merge.** The new primitive is last in `mt-facilities`' table (its count 67, mt-tx's
286); WS-K44 and WS-RJ3 may add rows too. `ToolSession`, `PackageManager`, `SourcesWriter`, the
notifier and `McpEndpoint` are WS-K44's files as well. A new method that hands `notify:` a record
in a workspace's evaluation must join `SystemChangeNotifier class >> announcingMethods`, and a new
request to one of the six services its protocol list.

Checks (the Mac, no timed runs; 2026-11-25 21:46; targeted, the integrator's batch runs
`scripts/check.sh`): `Mcp-Server`, `Web-Server`, `Web-Tools` and `Kernel-Tests` under the reference
and the parallel executor (1 414 each, 0 failed); the image suite once on a fresh image (2 088
tests: 1 958 passed, 130 skipped, 0 failed); `Conformance-LevelZero` under `--level0` (48 passed,
34 broad-only skipped) and `--level0=broad` (82 passed), under both executors; `cargo test` of
mt-tx, mt-facilities and mt-interp's unit tests; `manytalk`'s unit tests (133), `--test serve`
(40), `--test mcp` (18) and `--test journal` (9); clippy for mt-interp, mt-facilities and mt-tx on
macOS and `x86_64-pc-windows-msvc`, rustdoc, rustfmt; `manytalk lint corpus`;
`tools/docs_check.py`; `cli_doc_check`; `tools/plugin_check.py` (10 of 10); every group's probe
before (main's binary and image) and after, with its control.

### After the review (2026-11-25 23:30)

The independent review asked for M1 and M2 before the merge and for the rest fixed or stated; its
probes `r1_claim` and `fuzz_args` were rerun against the fixes.

- **M1: group 1 was open two ways.** `PackageManager basicNew publishClass: #classDefined of:
  McpEndpoint …`, an announcing method, made the evaluation McpEndpoint's writer — the image rule
  of `remember:at:kind:` left `#classDefined` out —, and a `#methodAdded` record of an existing
  image method sent to `changed:` did the same; then `isImageMethod:` answered false and the patch
  installed unasked. Now the decision is the install point's: its check asks the notifier whether
  the target is the image's code (`isImageMethod:side:selector:`, `isImageName:`), and a target
  that does not exist is noted absent there (`noteAbsent:`, at most `absentLimit` notes); a
  workspace's evaluation's record of any kind takes the empty entry of image code that exists only
  for a target so noted (`takeAbsent:`), so that a method, a class or a global the evaluation
  added is its own and nothing that existed is. `testAnEvaluationClaimsNoImageCodeByARecord` has
  both routes. `r1_claim` control, classdef and added: `#refused`, the image's method still the
  image's; the control unchanged.
- **M2: `isNil` and `notNil` are sends.** Some boundaries asked an argument `notNil` or `isNil`
  before telling its class (the notifier's `client:ofSession:`, `changesSince:`, the prefix, the
  names; `PackageManager >> isPlainName:`; three of the sources writer's; three of the
  listener's): a program's `notNil` ran in the service's turn. Each now compares with `== nil` or
  `~~ nil`; the tests' program classes fail `isNil` and `notNil` too. `fuzz_args` over the
  notifier (63 requests), the manager (34), the Transcript (8), the listener (53) and the sources
  writer (33): nothing ran in a turn; `r2_notnil` manager and notifier: nothing ran.
- **m1**: SECURITY.md, the CHANGELOG and K.4's line say what holds after M1 and M2; the residue is
  restated above ("What stays").
- **m2**: ADR-017's amendment states the cost: about two sends more per turn, some 1 % of a short
  turn, and a service's linear protocol scan of up to 28 selectors.
- **n1, the naming's run**: a run is told by the stream's `life`, the host's clock less the run's
  own; where the host serves no clock (`life` 0) the naming now stays open, so that a saved image
  restarted is named again. Stated: a step of the wall clock over two seconds within a run reopens
  the naming for that run.
- **n2**: `SourcesWriter >> announce:in:` joined `announcingMethods` (by its class's name, Web-Tools
  loading after System), so that a writer a workspace's test run makes announces what it reads
  from disk.
- For the merge: WS-K44's announcing pairs (`Behavior class >> in:addSelector:withMethod:`,
  `in:removeSelector:`) replace the first two of `announcingMethods` (the reviewer's diff).

Checks of the fixes (2026-11-25 23:34): `Mcp-Server`, `Web-Server`, `Web-Tools` and `Kernel-Tests`
under the reference and the parallel executor (1 414 each, 0 failed); the image suite once on a
fresh image (2 088 tests: 1 958 passed, 130 skipped, 0 failed); `Conformance-LevelZero` under
`--level0` (48 passed) and `--level0=broad` (82 passed); `manytalk`'s `--test serve` (40), `--test
mcp` (18) and `--test journal` (9); `manytalk lint corpus`; `tools/docs_check.py`;
`tools/plugin_check.py` (10 of 10); the review's `r1_claim`, `r2_notnil` and `fuzz_args`, and every
group's probe of the slice, rerun.

## Implementation notes of slice WS-MV8 (2026-11-25)

The administrator's decision D146 (2026-11-25 21:22, answering the option D144 left open: "yes,
please build it as an overridable setting with a default name "e.g. just ClaudeMCP""), K.4 amended
above; WS-MV7's first item for the administrator. Begun 2026-11-25 21:45 on main 36b353d3; these
notes 22:07.

**What was built.**

- **The setting.** `plugin.json`'s `userConfig` option `writer` — "One writer name for all your
  Claude Code sessions", `ClaudeMCP` by default, its description in the style of `browser` and
  `watch`: what one writer means, the grant, two sessions at once, the empty value —, and
  `.mcp.json` passes `--writer ${user_config.writer}`. `manytalk mcp --writer <name>` and `serve
  --mcp --writer <name>` (`NoticeOptions::parse_writer`, its `writer` beside `watch`, `approval` and
  `approveIn`; the host pair `writer`, absent for none; a supervised child gets the same
  arguments): the word `session` (`PER_SESSION`, the review's m1) and an empty value are none,
  D144's writer per session; a value beginning `${` is `ClaudeMCP`
  (`DEFAULT_WRITER`), as `--browser`'s placeholder is off; anything else is visible ASCII (33 to
  126) of at most 64 bytes (`WRITER_LIMIT`), not in a session id's shape, or a usage error at the
  start (exit 2) that says why.
- **The writer.** `McpEndpoint >> host:` takes `writer` (`writerName`, checked again by `class >>
  isWriterName:`; `writerName:` for the tests). `openWorkspace:` notes for a workspace, in the
  three holders of the client table as before (`noteClient:ofHandle:` — the endpoint's
  `writerClients`, the notifier's service, the journal's recorder), its writer's client
  (`writerClientOf:`): the name where one is set, else the session (D144), nil for a workspace
  without a `client`. `SystemChange class >> writerNameOf:clients:` words a client that is a
  session id (`SystemChange class >> isSessionId:`, which `McpEndpoint class >> isSessionId:` now
  asks) `Claude Code session <id>`, any other `Claude Code <name>`, so that the endpoint's checks
  (`othersOf:for:`), the install point's (`isAnotherWriter:than:`) and the record's `name` see one
  writer. The workspace keeps its own `client`, the session: the hook's count (`notices`), the
  channel's binding (`boundClientOf:`, `clientRefused`) and `open_workspace`'s answer are the
  session's still.
- **The journal and the restore.** A line's `client` is the writer's client, the name under a
  name; the host's reader takes it as it is (visible ASCII, at most 128 bytes), so
  `crates/manytalk/src/journal` is unchanged. `restoreWriters:` and the replay's
  `noteClientOfLine:` read an entry's client as a session id or a writer name
  (`writerClientOfLine:`), whatever name the endpoint was given now.
- **The grant.** Keyed by the writer as before (`grantFor:`, `grantOf:`,
  `endGrantsWithoutWorkspace`): under a name every session's workspaces share it, and it ends when
  the name's last open workspace closes, at Revoke and at the endpoint's stop. Its words name the
  writer: `McpApproval class >> grantWordFor:` and `grantMeaningFor:` (nil, D145's "this
  session"), `beGrantableFor:` keeping it as the approval's `grantee`, `choices`, `dialogMessage`
  and `decisionIn:` reading the approval's own word, the endpoint's message too (`namedWriterOf:`).
  The page: `boardRecordOfGrant:` adds the writer as a seventh value, `ToolSession >>
  describeGrant:` answers it as `writer`, `grantText` (`web/mt-approvals.js`) names it; `WebAssets`
  regenerated. `image_info` answers `writer` (null for a writer per session).
- **Tests.** `McpEndpointTest`: `testOneWriterNameMakesEveryClaudeCodeSessionOneWriter` (two
  sessions' workspaces open at once under one name: a save over the other's unasked, an evaluation
  over it too; the notices still the workspace's; `open_workspace` answering the session; the hook
  counting the session's workspaces alone; a workspace without a `client` asked; `image_info`'s
  `writer`), `testAnotherWriterNameAsksAndNoNameKeepsAWriterPerSession` (the host's `writer` taken
  or, empty, absent, a UUID or with a space, not; another name asked, its grant worded for it; no
  name, the same session unasked and another asked, as D144),
  `testUnderAWriterNameTheGrantIsTheNames` (the grant's word in the enum, the dialog's text and the board; given in one session, another
  session's write under the name unasked; the board's record naming the writer; closing one of two
  workspaces keeps it, the last ends it; a later workspace asked) and
  `testAWriterNameIsTheSameWriterAfterARestart` (a restored entry whose client is the name: another
  session under the name unasked, its evaluation too; another name asked);
  `SystemChangeNotifierTest >> testAWriterNameIsOneWriterForEverySession`; `tests/journal.rs`'
  `one_writer_name_replaces_another_sessions_code_after_a_restart_unasked` (a clean stop, a new
  start under the name with another session id unasked; the line's `client` the name, the
  session's id in no line; under another name, and with `--writer ""`, asked; `image_info`'s
  `writer`); the CLI's flag and its refusals (`cli.rs`' unit test: a name, the placeholder, empty, `serve --mcp`; a
  space, a control character, a non-ASCII letter, 65 bytes, a UUID, no value, `serve` without
  `--mcp`); `tools/tests/test_plugin_check.py`'s `test_the_writer_option_and_its_argument`
  (`plugin_check.py`'s `OPTIONS` and `SERVER_ARGS` take the option and its argument).

**Departures and readings, each with its reason.**

1. *The wording `Claude Code <name>`*, the brief's: beside D144's `Claude Code session <id>` it
   says that the writer is Claude Code under the user's name for it; the default reads `Claude Code
   ClaudeMCP`, the grant's choice "replace, and don't ask again for Claude Code ClaudeMCP".
2. *The name is the client* in the three holders and in the journal's line, no new field: a
   session's client is a UUID (WS-MV7's n1) and a name never has that shape, so the one value
   tells them apart (`isSessionId:`) and the host's reader stays as it is. Under a name the
   journal's `client` no longer names the Claude Code session: the line kept it for the writer's
   sake alone, and the session is no writer then.
3. *A name in a session id's shape is refused*, beyond the brief's visible ASCII and 64 bytes: it
   would be that session's writer. `SystemChangeNotifierTest`'s MV7 test, which named sessions
   `mv7-notifier-session`, uses UUIDs now: under the new rule such a client is a name.
4. *A change keeps the writer it was made under*: the restore takes a line's client whatever the
   setting is now, so that after switching names, or between a name and a writer per session, the
   first write over the old writer's code asks once — the fail-safe direction; mapping every old
   line to today's name would hand the name code it never wrote.
5. *The setting is read at the server's start*, and a workspace's writer is fixed when it opens
   (the first naming stands); `writerName:` applies to the workspaces opened after it, as the tests
   use it.
6. *Two sessions at once under one name are one writer* (the integrator's reading in D146): the
   notices stay the workspace's (WS-MV7's departure 1), so each session hears of the other's change
   before its next code call (the gate), and a write on a base the other made stale is refused
   `stale`; only the dialog goes. With the plugin's stdio entry a second session on a project
   serves it read-only (WS-MV5), so the case is a shared `serve --mcp`, whose own `--writer` names
   its sessions. Said in the option's description, the guide, the workflow skill and SECURITY.md.
7. *A fork keeps its refusal*: a workspace whose `client` the stdio binding refuses
   (`clientRefused`) names no session and stays a writer of its own under a name too — the safe
   side; it opens its next workspace with its own id.
8. *The dialog's "who changed it"* names the workspace by number as before (`wordsOfWriter:`); the
   grant's words and the page's grant line name the writer.

**Checks** (the Mac, no timed runs; 2026-11-25 22:13). `Mcp-Server`, `Web-Server`, `Web-Tools`
and `Kernel-Tests`' `SystemChangeNotifierTest` on a fresh image under the reference and the
parallel executor (397 each, 0 failed); the image suite once under the reference executor (2 089
tests: 1 959 passed, 130 skipped, 0 failed); `cargo test -p manytalk` for the unit tests (133),
`--test cli` (4), `--test mcp` (18) and `--test journal` (10); clippy for macOS and
`x86_64-pc-windows-msvc` with the tests, rustdoc, rustfmt; `tools/plugin_check.py` (10 of 10) and
`tools/tests/test_plugin_check.py` (32); `manytalk lint corpus`; `web/embed.py --check`;
`tools/docs_check.py`; `tools/cli_doc_check.py`.

**For the administrator.**

- *D146's reading*, to confirm or change: the word `session` — typed in the option, since a cleared
  field may come back as `ClaudeMCP` — keeps a writer per session, as an empty `--writer` does; two
  sessions at once under one name replace each other's code unasked, the notices telling each.
- *For the administrator's Claude Code session* (no agent ran Claude Code): that `/plugin` shows
  the option with its default and its text; what a cleared field reaches the server as (the
  default, an empty argument — a writer per session —, or none, which the server would refuse as
  `--writer` without a value), and that `session` gives a writer per session; that two
  sessions one after another under the default replace each other's code without the dialog; and
  that the dialog's third choice reads "replace, and don't ask again for Claude Code ClaudeMCP".

### After the review (2026-11-25 23:38)

The review asked for m1 before the merge and for n1 to n3.

- **m1: a writer per session needs a word.** Claude Code's plugin reference calls a `userConfig`
  option's `default` the "value used when the user provides nothing", so a field the user clears
  may reach the server as `ClaudeMCP`, and the guide's "leave it empty" would not give a writer per
  session. `--writer session` (`PER_SESSION`) now means a writer per Claude Code session, as an
  empty value still does, and `session` is never a name (`parse_writer`, `McpEndpoint class >>
  isWriterName:`). The option's text, the guide, the workflow skill, `docs/use/cli.md`, SECURITY.md,
  the CHANGELOG and D146's reading above tell the user to type the word; `plugin_check.py` checks
  that the option's text names it (`PER_SESSION_WORD`). The flag keeps its two-argument form.
  Tests: the CLI's (`session` none, `sessions` a name), `test_plugin_check.py`'s writer test, and
  `McpEndpointTest`'s host `writer` of `session`.
- **n1**: `docs/use/web-tools.md`'s Standing grants and the grants' fields name the writer (`writer`).
- **n2**: WS-MV7's first item for the administrator reads as built.
- **n3**: `tests/journal.rs`' `a_per_session_change_stays_the_sessions_after_a_start_under_a_name`
  (`--writer session`, the line naming the session; a start under `ClaudeMCP`: the same session's
  workspace asked about its per-session code, the name's own code unasked).

Checks of the fixes (2026-11-25 23:43): `Mcp-Server`, `Web-Server`, `Web-Tools` and
`SystemChangeNotifierTest` on a fresh image under the reference and the parallel executor (397
each, 0 failed); `cargo test -p manytalk` for the unit tests (133), `--test cli` (4) and `--test
journal` (11); clippy for macOS with the tests, rustdoc, rustfmt; `tools/plugin_check.py` (10 of
10) and its tests (32); `manytalk lint corpus`; `web/embed.py --check`; `tools/docs_check.py`;
`tools/cli_doc_check.py`.

## Implementation notes of slice WS-RJ3 (2026-11-25)

WS-RJ2's re-check found that a local process with no token exhausts the parent's descriptors
within about six seconds: it connects to the held port and keeps the connections open, sending
nothing; the unsupervised `serve --mcp` has the same problem ("After the re-check", above). The
private port's handshake was bounded by WS-RJ2 (`mt_net::handshake`); the held port and the plain
serve port were not. Begun 2026-11-25 20:38; built and tested by 21:20.

**Reproduced first** (`flood_any.py`, the re-check's probe; release builds; the server's soft
limit 256, set before its exec; 25 s each; a client with the MCP token asking `image_info` every
2 s):

| Target | Rate | Before | After (the slice's last build) |
|---|---|---|---|
| held port | 50/s | the parent at its limit (259 `lsof` lines) from 6 s; 3 asked, 1 answered after 20.3 s, then resets | parent 58, child 8, flat; 12 of 12 answered, at most 0.38 s |
| held port | 200/s | the parent at its limit from 6 s; 4 asked, 1 answered after 10.7 s | parent 58, child 8; 12 of 12, at most 0.37 s |
| unsupervised `--mcp` | 50/s | 30 descriptors but the accept starved — every silent connection a task polling it on one of the pool's four threads —; the second request unanswered for 23 s, 572 connects refused | 55 descriptors, flat; 13 of 13, at most 0.29 s; none refused |
| unsupervised `--mcp` | 200/s | none answered in 20 s; 2 294 refused | 55; 13 of 13, at most 0.29 s |

**What was built.**

- **`mt_net::admission`** (new): an `Admission` holds a listener's connections that have sent no
  request. A connection is admitted — answered by the accept, or forwarded — once it has sent its
  request's whole head, through the blank line (`MAX_HEAD`, 16 KiB, the image's
  `maxHeadBytes`; a longer one passes, for the image to refuse as before), or a whole line of it
  that presents one of the server's tokens: the request line's `token=` (the page's), an
  `Authorization: Bearer` header (the MCP token's), compared in constant time. That is enough: the
  image refuses every request without a token before it reads a body and answers every other with
  `Connection: close`, so a connection that sent its head is served and closed at once, or is a
  client's — a tab's WebSocket, an exchange's event stream —, which nothing here limits. Until
  then a connection waits among at most `AdmissionRule::pending`, looked at without blocking at
  every turn of the accept, its bytes read and kept (`Admitted::prefix`, which the image's first
  reads answer — `ConnectionEntry::prefix` — and the hop sends first); it is closed unanswered once
  it waited `FIRST_REQUEST` (ten seconds, the image's `headTimeoutMillis`), when it fails, and as
  the oldest when the set is full, but only once it waited `EVICT_AFTER`: a full set of younger
  connections, a burst of genuine ones, leaves the next in the backlog for a moment. FreeBSD's
  `accf_http` accept filter does the same in the kernel; this is std alone.
- **The limits** (`pending_for`), read from the process's descriptor limit at the start: a quarter
  of what is left once `RESERVED_DESCRIPTORS` (64) are set aside for the process's own files — the
  standard streams, the image, the journal, a sources file being written, the child's pipes, the
  trace, the listeners: a served image held 4 at rest, the supervisor about 10 —, between
  `PENDING_MIN` (8; below a limit of 64 an eighth of it, at least one) and `PENDING_MAX` (64): 48 at
  macOS's default of 256, 64 from 320 on and where no limit is known (Windows, which counts no
  socket against one). Three quarters stay for the connections that sent their requests, which
  cost the supervisor four descriptors each (the client's socket and the hop's, each cloned for its
  second thread) and the image one: 36 such connections at 256 under the supervisor, 144 in an
  unsupervised server. `EVICT_AFTER` is 20 ms — a local client's head arrives within a millisecond
  of its connect — so that a full set lets the accept take 2 400 connections a second at 48.
- **The descriptor limit without a foreign function** (`mt_platform::descriptor_limit`, ADR-007's
  rule): the soft column of `/proc/self/limits` on Linux, a file; `ulimit -n` of `/bin/sh -c` on
  macOS and the other POSIX systems, a process, whose limits are this one's; none on Windows. An
  `unlimited` or unreadable limit is `None`, the most waiting connections.
- **Never an accept that fails to the image, never a spin.** `mt-net`'s accept, every listener's,
  looks for a free descriptor before it accepts (`descriptor_free`: a copy of the listener's
  descriptor made and closed) — macOS's `accept` drops the connection it finds no descriptor for,
  which may be a genuine one (XNU closes it rather than leave it queued) —, and when none is free,
  or the accept failed for lack of one all the same (`descriptors_exhausted`: `EMFILE`, `ENFILE`,
  `ENOBUFS`, `ENOMEM`; `WSAEMFILE`, `WSAENOBUFS`), it closes the oldest waiting connection for the
  next one and tries again at once, or with none to close waits, from `ACCEPT_POLL` doubling up to
  `EXHAUSTED_BACKOFF` (250 ms) while descriptors stay short: the image sees a timed-out accept,
  never an error. An accepted connection under a gate leaves one descriptor free behind it, a
  waiting connection closed for it where none is: what the image does with a connection takes one
  too (its hand-over's key is entropy, read from `/dev/urandom`), and without it the image closed
  the connection it had just been handed. `ECONNABORTED` (a peer gone before its accept) is the
  next connection, no error.
- **The unsupervised server** (`serve.rs`): the host holds the listeners the setup doit binds to
  the rule — `ServicePool::admit_listens`, set around the doit and cleared after it, so that a
  listener a workspace binds later, for a protocol whose server speaks first, stays as it was, and
  a test run's listeners too —, with both tokens. `manytalk mcp --web-port`'s listener the same
  (`mcp.rs`), the page's token being the image's there.
- **The held port** (`supervisor.rs`): the acceptor admits before it hands a connection to a
  thread of its own, which connects to the child; a waiting connection costs one descriptor and
  no thread, and its child nothing. The listener blocks while none waits, so an idle server costs
  nothing, and is looked at every `ACCEPT_POLL` while some do; the descriptor look before each
  accept, the shed and the backoff as `mt-net`'s, with a line on standard error at most every ten
  seconds (`manytalk serve: no file descriptor was free for a connection on the held port (the
  limit is <n>); …`). A connection that sent its request takes the descriptors it needs — the hop,
  the two clones — before a waiting connection keeps them (`with_descriptor`: on exhaustion the
  oldest waiting connection closed and the call tried again, 40 times at most, 5 ms apart). The
  bytes the admission read go to the child first and into the capture of a `POST /mcp`, so the
  deadlines and the answers at a crash are as before. The m8 hang ("accepted no connection for
  30 s while one waited") counts admitted connections alone, so a flood is no hang.
- **The handshake** (`mt_net::handshake`) sheds its oldest pending connection too when an accept
  finds no descriptor (`shed_oldest`).

**Departures and decisions of the slice, each with its reason.**

1. *A complete request is the whole head, not the head and its body*: the image decides on the
   head — it refuses a request without a token before it reads a byte of a body (WS-MC3's m8) —, so
   a body never holds a connection that has no token, and a token-bearing exchange is a client's.
   A body read to its end would cost the parent a megabyte a connection for nothing.
2. *A token in a line passes a head not yet whole* (the brief's "a connection with a valid token
   does not count"): a client whose head comes in pieces is never closed for a flood. Within the
   ten seconds every genuine local client's head is whole anyway.
3. *The oldest goes only once it waited 20 ms* (the brief: the oldest closed first): without the
   floor a burst of genuine connections, each accepted before its head arrived, could close its own
   members (`many_connections_at_once_are_all_served`, 64 at once, against 48 waiting at 256); with
   it a full set of younger connections waits in the backlog for a moment instead.
4. *The listeners the setup binds, not every listener*: a listener the image binds later — a
   workspace's server that speaks first, a test run's (`NetSocketTest`, `HttpServerTest` under
   `run_tests`) — would never see its connections under an HTTP rule. The rule is set around the
   doit and cleared after it.
5. *Look before the accept* (found while testing): macOS's accept that finds no descriptor drops
   the connection at the head of the backlog, so the first version, which shed after a failed
   accept, closed the very genuine request it then had room for. And a connection answered under
   exhaustion left the image no descriptor for its hand-over's entropy (found the same way): the
   accept now leaves one free.
6. *The floor below a limit of 64*: at a limit of 12 the first version's eight waiting
   connections took every descriptor the image had, and genuine requests waited for the ten
   seconds to pass; an eighth of the limit leaves the image its own.
7. *A connection that sent a whole head without a token is a request*: `GET /favicon.ico` and the
   like are answered and closed by the image as before, so a flood of them costs the image its
   work, not its descriptors, and is not this slice's bound.

**Not built, recorded.** The image's pool has four threads, and every connection the image holds —
a tab's session polling its socket every 20 ms, a connection task reading the rest of a head that
presented a token — takes one for the length of its read, so a few dozen of the server's own
clients slow its accept (`an_accept_that_finds_no_descriptor_keeps_the_server_serving`'s tabs);
silent strangers no longer reach the pool, which was the slice's case. Under the supervisor a
connection that sent its request and waits for a child that serves (a restart) keeps its
descriptor and its thread up to `ROUTE_WAIT`, as before.

**Tests.** `mt-net`: `admission`'s unit tests — the limits from the descriptor limit, a request as
a whole head or a token's line, a whole head passing at once with its bytes, a silent connection
closed unanswered at its wait, a full set closing its oldest only once it waited, a token passing a
partial head and a long head passing for the image, the exhaustion's error codes —, the handshake's
shed, and `tests/pool.rs`' `an_admitted_listener_answers_only_connections_that_sent_a_request`
(six silent connections and a half head beside a genuine one split in two writes, which is accepted
within half a second and read whole, the prefix first; the oldest two closed for newer ones within
the wait, the rest at it; a listener bound after the rule was cleared plain). `mt-platform`: the
descriptor limit's two forms and this process's. `tests/supervisor.rs`:
`silent_connections_to_the_held_port_leave_its_clients_served` (the limit 256 set before the exec;
up to a hundred silent connections a second for eight seconds; a genuine `GET /mcp` through the
held port within two seconds every time; a tab's WebSocket and an evaluation's event stream —
progress at five and ten seconds, its answer at fourteen — open across the flood and answering
after it; all but the waiting few closed by the parent; no hang, no restart). `tests/serve.rs`:
the same over an unsupervised `serve --mcp` (`silent_connections_to_the_served_port_leave_its_clients_served`),
and `an_accept_that_finds_no_descriptor_keeps_the_server_serving` (the limit 24; two dozen tabs'
upgrades take what the three waiting connections leave, silent ones keep coming; the server stays
up — its CPU time printed, 1.8 s in three seconds on the debug build, the tabs' sessions polling —
and once the tabs close a genuine request is served, 1.3 s after; before the slice, by the probe on
release builds, 11.9 s, the accepts having failed and dropped what came). The tests set the limit
through `/bin/sh -c 'ulimit -S -n <n> && exec …'` (`common::manytalk_with_descriptors`): no foreign
function in the tests either.

**Readings at a tiny limit** (release builds, the scratch probes `exhaust.py`, `exhaust2.py`,
`exhaust3.py`): the held port at a limit of 16 under a hundred silent connections a second — the
parent out of descriptors, its line on standard error twice in fifteen seconds — answered seven of
seven requests within 0.33 s; the unsupervised server at 16 answered every request within 35 ms,
using 0.23 s of CPU in five seconds; at 12 (one waiting connection) every request was answered,
the latency growing to 3 s with the backlog, where the first version left two of four unanswered.

**For WS-MC4's Windows visit** (untested there; clippy and rustdoc for `x86_64-pc-windows-msvc`
pass): Windows counts no socket against a descriptor limit, so `descriptor_limit` answers `None`
and 64 connections may wait; `WSAEMFILE` and `WSAENOBUFS` are the exhaustion's codes; the
non-blocking reads of a waiting connection (`WSAEWOULDBLOCK`) and its return to blocking mode
before the image reads it under ADR-024 B.12's `WSAPoll`; the held port's acceptor switching its
listener between blocking and non-blocking mode. Run there: `cargo test -p mt-net` and
`tests/serve.rs`' and `tests/supervisor.rs`' three flood legs (without a limit there: the flood
alone, whose starvation of the pool Windows shares), and the probe (`flood_any.py`, the limit 0)
against `serve --project --mcp` and `serve --mcp --image`.

## Implementation notes of slice WS-MC4 (2026-11-25)

The Windows visit (I's row, J8's "an hour longer", K.9's "half an hour more"): the console's
Ctrl-C (D139, WS-K38's point 3), the supervisor's Windows half (WS-RJ2's "For WS-MC4's Windows
visit"), WS-RJ3 there, and the rest of the row as far as the window allowed. The administrator's
Windows machine, ours alone this evening; begun 21:28 on `ws-rj3` (f72559d9), these notes 22:13.
Every leg over ssh, its servers on `--port 0`, every process stopped by its exact pid; the debug
build but where a release is named. What needs a person's keyboard, a visible window or Claude Code
is written as steps for the administrator (kept outside the repository).

**Built.**

- **`SetConsoleCtrlHandler`** (`mt-platform`'s `windows/console.rs`; ADR-007's note), as WS-K38's
  point 3 designs it: the Windows arms of `on_termination` and `on_termination_unless_ignored`
  register one handler; Ctrl-C and Ctrl-Break mean `SIGINT` (`TerminationSignal::Interrupt`), the
  window closed `SIGHUP` (`Hangup`); two atomic stores and TRUE, a closed window answered after up
  to 4 s (`CLOSE_WAIT`), logging off and shutting down FALSE; `end_by` exits with `0xC000013A`
  (`CONTROL_C_EXIT`). The callers' POSIX guards went: `manytalk mcp`'s front, the supervised
  child (a process group of its own, so Ctrl-C does not reach it, but Ctrl-Break and a closed
  window do, which would end it before its parent decided: a crash the parent restarts) and
  `serve`'s token-file watcher. Their messages name what is caught on each system
  (`output::TERMINATIONS`).
- **A supervised serve child no longer asks what its standard input is** (found first: every
  supervised `serve --project --mcp` hung on Windows, on main as on the branch, and with it every
  `serve` leg of `tests/supervisor.rs`). The child built its image and never served: `serve_with`
  asked `stdin_kind()` of the parent's pipe, whose handle a synchronous read of the child's
  demultiplexer held, and on Windows the query (`GetFileType`, std's terminal test) waits behind it.
  The child takes its stop from its parent alone; it no longer asks.
- **A console whose host ended is a reader gone** (`output::reader_gone`): every write to it
  answers `ERROR_PIPE_NOT_CONNECTED` (233), which std leaves uncategorised (read by a probe of the
  slice's own), so `serve`'s stop panicked on its next line (exit 101) and left its token files;
  233 is now a broken pipe there — the hook removes the files and releases the lock, exit 141.
- **A byte-order mark is no part of a Tonel file** (the row's "Tonel files saved by an editor with a
  byte-order mark"): the build refused a class file an editor saved with one (`'Package', 'Class'
  or 'Extension' expected, found "\u{feff}…"`); `mt_syntax::tonel`'s file reader drops a leading
  mark. The poll listed such a file whole as one that does not read as Tonel text, its changes not
  taken in; the host's `sourcesDiverged` now hands both texts to the image without the mark, so a
  file saved again with one and no other change is its base again, and one with an edit shows its
  method. CRLF line ends read already.
- **A stamp is trusted only for a file left alone two seconds** (the row's "the poll's times on
  NTFS"): on Windows a stamp is the size and the time alone (WS-MV5's n2), and NTFS takes its time
  from a clock that ticks every few milliseconds, so two writes of the same size within one tick
  shared a stamp and the second was missed — `journal.rs`' comparison test failed so there, once
  in two runs. The journal's compare and the sources' poll now read and hash a file modified within
  `sources::SETTLED_AFTER` (2 s) whatever its stamp, git's "racily clean" rule; the cost is a read
  of the files written in the last two seconds. *A known limit* (the review's m2): the age is
  measured against now, not against when the base was taken, so a same-size rewrite within one
  NTFS tick of the base's own write is still missed for good when no poll or compare runs within
  those two seconds; recording the base's time and distrusting a stamp within a tick of it would
  close it, left for a later slice.
- **Two test fixes**: `mt-platform`'s `nothing_is_installed_elsewhere` held for Windows too;
  `tests/mcp.rs`' disk leg put a Windows path's backslashes into a JSON string unescaped.

**The legs.** Before: main (36b353d3) built there; after: the branch.

| Leg | Before | After |
|---|---|---|
| (a) `serve --mcp --token-file` in a console, Ctrl-C; Ctrl-Break | ended `0xC000013A`, both files left; the same | ended `0xC000013A`, both files removed; the same |
| (b) its console window closed | not drivable over ssh: the administrator's step; its console host ended instead: exit 101 (a panic writing to the gone console), files left | the host ended: exit 141, both files removed (`reader_gone`); with standard error a file, a clean stop, exit 0 |
| (c) `mcp --project … --web-port 0 --token-file` in a console, Ctrl-C | `0xC000013A` in 1.1 s, the lock's pid and the file left | a clean stop, exit 0 in 1.2 s (a debug build), the lock's pid cleared, the file removed |
| (c) its console host ended | exit 0 in 0.4 s (its input ended), lock cleared, file removed | the same |
| (d) a server started with Ctrl-C ignored, Ctrl-C; then Ctrl-Break | serving on; ended, files left | serving on; ended `0xC000013A`, files removed |
| (e) Ctrl-C in Git Bash's mintty | — | the administrator's step |
| (f) Ctrl-C in Claude Code's console | — | the administrator's step |
| (g) `cargo test -p mt-platform` there, the handler called directly | — | 52 passed, `the_console_handler_sets_the_flag_and_answers_handled` among them |

The events were sent as a person's keyboard sends them to a console's processes:
`GenerateConsoleCtrlEvent` from a helper process of the slice's own that attached to the
server's console (a PowerShell script's own declaration; nothing of it in the repository), each
server in a console of its own whose launcher set whether its children take Ctrl-C — a process
an ssh session starts inherits Ctrl-C ignored, which is leg (d) by itself.

**The supervisor's Windows half** (WS-RJ2's list).

- `CREATE_NEW_PROCESS_GROUP`: Ctrl-C reaches the parent alone (leg (c), the supervised `mcp`:
  the parent's clean stop, its child stopped by it); Ctrl-Break and a closed window reach the child
  too, which now ignores them as on POSIX.
- `TerminateProcess` as the kill and the restart: `tests/supervisor.rs` there, 18 of 18 (the
  `SIGSTOP` leg is POSIX's), once the hang above was fixed.
- A pipe's end reaching the child: the parent ended by `TerminateProcess`, its child ended within
  moments.
- Claude Code's stop over two processes (standard input closed, the tree ended 300 ms later): an
  idle supervised `mcp --project` ended within the 300 ms by itself, twice, its lock cleared and
  no temporary left, the next start taking the project.
- The forwarding and the handshake on Windows' loopback: the supervisor's legs above; a socket
  bound with `SO_REUSEADDR` to the live child's private port beside it is refused (`WSAEACCES`),
  and ten authorised requests meanwhile were answered, nothing reaching another socket; a dead
  child's port taken over (`the_hop_greets_no_stranger_and_a_taken_port_receives_no_request`)
  receives no request. Another user's process: no second account and no elevation here — the
  administrator's step.

**WS-RJ3 on Windows.** Its legs in `tests/supervisor.rs` and `tests/serve.rs` pass there (no
descriptor limit: the flood alone). The probe (`flood_any.py`'s Windows copy, the handles counted by
PowerShell; 200 silent connections a second for 20 s, a debug build): the held port, 1 629 silent
connections, 7 of 7 genuine requests answered, at most 1.04 s, the parent's handles flat at about
158 and the child's at 90; the unsupervised `serve --mcp`, 1 689, 7 of 7, at most 0.85 s, flat at
146. Main's: the held port never served (the hang above); the unsupervised server answered none in
20 s, 18 connects refused — the pool's starvation of WS-RJ3's notes, which Windows shares.

**The rest of the row.**

- *The token files' access*: a token file and the directory made for it under the profile inherit
  the profile's: the user, `SYSTEM` and the Administrators, full control each, nobody else; the
  default directory (`%USERPROFILE%\.manytalk\tokens`) the same, read under a scratch profile.
- *The helper's shell*: `manytalk mcp header --port <n>` prints the same header from PowerShell and
  from `cmd`; which shell Claude Code runs it in is the administrator's to read.
- *The lock under `LockFileEx`* (WS-K35): while `manytalk mcp --project` runs, `build\mcp.held` is
  locked (another open is refused, a sharing violation), `mcp.lock` holds the pid readable, and the
  stop empties it; `tests/mcp.rs`' two-process leg passes there (13 of 13).
- *The guide's section 4*, walked through in a scratch place standing for the profile, from an
  archive `scripts/package.sh` made there: the hash check, `Unblock-File`, `Expand-Archive`, the
  junction, `manytalk --version` found as `manytalk.exe` through it, `run --eval`, `test
  --project` on a copy of the example, the junction removed and the release kept. The `PATH` line
  changes a user setting, which the visit changes nothing of: for one process only. Whether
  Claude Code starts the plugin option's default `manytalk` as `manytalk.exe` is the
  administrator's step (Windows' process creation adds `.exe` to a name without one).
- *The 300 ms stop* and *`mcp.held`*: above.
- *The poll's times on NTFS*: no timed runs this round; a file saved again was seen at the next
  call's poll; a same-size rewrite within a clock tick was not, before the settled rule above.

**After the review** (2026-11-25, 23:49). M1: the two flood legs kept every silent connection open
in the test process (about 800), so under a Terminal's default limit of 256 the test ran out first;
the flood now lets go of what the server closed and counts what it opened — both legs, and the
exhaustion leg, pass under `ulimit -n 256` in a fresh shell. m1: the sources writer refused every
save into a file that begins with a byte-order mark (`headerEndOf:` answered nil); it reads past
the mark and keeps it on every edit (`SourcesWriter >> bomSizeOf:`, `SourcesWriterTest >>
testAFileWithAByteOrderMarkIsEditedAndKeepsIt`, both executors). m2: stated above as a known
limit. m3: the exhaustion leg's first answer may wait up to 45 s for the image to wind the tabs'
sessions down under load; the three after it must each come within two seconds. n1: the free
descriptor look of WS-RJ3 (a copy of the listener's descriptor made and closed before each
accept, every 5 ms while the pool's accept idles; on Windows a `WSADuplicateSocket`) is left as it
is. n2: the journal's directory ACL outside the profile was not read by the visit; the documents
say so, left for a later visit.

**For the administrator** (steps kept outside the repository): (b) the window's X on a serving
console; (e) Git Bash's mintty; (f) Ctrl-C in Claude Code's console; the plugin from the zip with
the option's default; Claude Code's elicitation dialog on Windows; which shell runs the helper and
whether its debug log records the header; two Claude Code sessions on one project; another user's
process at the private port.

**Checks.** On Windows (the branch at c3266e5b, a debug build): `mt-net` 24, 12 and 8,
`mt-platform` 52, `mt-syntax` 57, 2 and 1, `manytalk`'s unit tests 136 (five times in a row),
`tests/supervisor.rs` 18, `tests/serve.rs` 37, `tests/mcp.rs` 13, `tests/journal.rs` 9 and
`tests/project.rs` 6, every one passing. On the Mac: `mt-net`, `mt-platform` 37 and `mt-syntax`;
`manytalk`'s unit tests 136, `tests/serve.rs` 42, `tests/supervisor.rs` 19, `tests/mcp.rs` 18,
`tests/journal.rs` 9 and `tests/project.rs` 6; clippy (`-D warnings`, all targets) of the four
crates for macOS and `x86_64-pc-windows-msvc`; rustdoc of them for both; rustfmt;
`tools/docs_check.py`; `cli_doc_check`; `tools/plugin_check.py --static` (6 of 6).

## Implementation notes of slice WS-MV9 (2026-11-25)

A bounded look (about 75 minutes, the Mac) at the TESSERA session's observation 4: on its binary
over main e8a87a3f, before WS-MV7's D144, `save_method` of an existing method — an earlier
workspace's version replaced from a later workspace — ran until the client's limit (the plugin
entry's 1 560 s) twice in a row, with no dialog in the terminal or the browser page and no notices,
while `evaluate` in the same workspace answered; not reproduced after a restart on 36b353d3, where
D144 asks nothing. But K.4 item 6 has an approval expire after ten minutes (`McpApproval
lifetimeMillis`) and a held call answered `approvalTimedOut`. Begun 2026-11-25 23:22 on main
36b353d3; these notes 23:42.

**What was tried.** A small client of the slice's own (Python, outside the repository; no model
called) over real pipes and HTTP, with two workspaces without a `client` — A writes a method, B
reads it and saves over A's version, so that B's save asks —, against images built from the
corpus with the lifetime shortened to 30 s (a copy, never a shipped setting) and then the real ten
minutes, side by side:

| Path | The held call at expiry | The page | B's next call |
|---|---|---|---|
| `manytalk mcp`, legacy (2025-11-25), elicitation declared, `elicitation/create` never answered, with and without `--web-port` | `approvalTimedOut` at 30.0 s and at 600.1 s | listed, then withdrawn | served |
| the same, every other answer of the client's — decline, cancel, an error response, accept without content, a null result, a response to another id | declined at once (the last: timed out) | withdrawn | served |
| the same, the client's `notifications/cancelled`, then the save again | nothing for the cancelled call; the new one timed out | withdrawn | served |
| `manytalk mcp`, 2026-07-28, elicitation declared, never retried | `input_required` at once, no call held; the approval forgotten at expiry, the model's repeated call asked anew | withdrawn | served |
| a client without elicitation, with and without a page | `approvalPending` / `approvalUnavailable` at once | withdrawn at expiry | served |
| `--approve-in browser`, no tab: legacy with the dialog's `continue`, or unanswered | `approvalTimedOut` at 30 s and 600 s | withdrawn | served |
| `--approve-in browser`, no tab: 2026-07-28 retry with `continue` | held 60 s (`browserHoldMillis`), asked again, as designed; timed out where the approval expires within the hold | withdrawn | served |
| `--approval task`, tasks extension, never updated | the task completed with `approvalTimedOut` at 30 s and 600.3 s | withdrawn | served |
| `serve --mcp`, legacy session, unanswered or `continue` under `--approve-in browser` | `approvalTimedOut` as the stream's last event, the stream closed, at 30 s and 600 s | withdrawn | served |
| `serve --mcp`, 2026-07-28 | as over stdio | withdrawn | served |
| TESSERA's shape: `manytalk mcp --project`, session 1's workspace saves `Square >> area`, a new session's workspace replaces it (asked: "another workspace (before the restart)") | `approvalTimedOut` at 30 s | listed, withdrawn | served |

Main and e8a87a3f's tree (its corpus's lifetime shortened the same way) behave alike: the expiry
code is the same in both. **No path holds a call past the approval's expiry**, and nothing else in
the endpoint holds a call while the endpoint serves others: a write's handler runs in the
endpoint's process (its session's `code.save`), so a save blocked anywhere but at the approval
would have blocked the `evaluate` that answered. The held save was not reproduced.

**What was found: an unanswered question is never withdrawn from the client.** In the legacy era
the endpoint asks by its own request, `elicitation/create`. When the approval was forgotten without
the client's answer — expired, answered in the browser page, its call cancelled, its workspace
closed — the call was answered but the request stayed open: the client's dialog, if it showed one,
waited for an answer nobody took (a late answer is ignored), and `manytalk mcp`'s supervisor, which
holds every deadline while a request of the image's waits for the client (WS-RJ2's `Tracker`,
`server_requests`), held them for the rest of the child's life, since the client never answers
such a request: a hung image after the first unanswered question was never asked (its ping) nor
restarted. **Fixed:** `McpEndpoint >> withdrawRequestOf:how:`, from `drop:how:` and from
`takeBrowserAnswer:`, sends `notifications/cancelled` naming the request — the cancellation page of
revision 2025-11-25: either side may cancel a request it issued and believes in progress —, with a
reason, on the call's stream before the call's own answer; the client's own answer clears the
request first, so that nothing is cancelled after it. The supervisor's `Tracker::child_message`
takes the image's cancel as the end of its request. Tests that fail without the fix:
`McpEndpointTest >> testALegacyQuestionNobodyAnswersIsCancelledWithItsApproval` (the expiry, the
page's answer, the client's cancel, the close; none after the client's answer) and
`supervisor::tests::an_elicitation_the_image_withdraws_holds_the_deadlines_no_longer`.

**What the slice reads into the observation, for the administrator's session.** On the server's
side every way of asking answers in time; what stays is the client's. Two readings fit what was
seen and are for Claude Code to show, not for an agent to run: (a) under 2026-07-28 Claude Code was
answered `input_required` at once and itself waited on a dialog it never showed — no call of the
image's was held, the page listed the approval for its ten minutes and then withdrew it, which a
look at the page after that would not see; (b) under a legacy revision Claude Code kept the tool's
call open while its own handling of the image's `elicitation/create` waited, and so never took the
image's `approvalTimedOut` — the withdrawal built here would end that wait, if Claude Code honours
a server's cancel of its request. A step for the administrator's session (outside the repository):
an approval left unanswered for ten minutes, read with `--trace-file` — which revision was
negotiated, whether the dialog showed, whether the `approvalTimedOut` line was written and whether
Claude Code then ended the call.

**Checks** (targeted, the Mac; 2026-11-25 23:45): `Mcp-Server` under the reference and the
parallel executor (115 each, 0 failed); `cargo test -p manytalk`'s supervisor unit tests (13),
`--test mcp` (18) and `--test supervisor` (18); clippy for `manytalk` with its tests, rustdoc,
rustfmt; `manytalk lint corpus`; `tools/docs_check.py`; `tools/cli_doc_check.py`; the slice's
client against the fixed build — the expiry over stdio and HTTP and the client's cancel, each with
its `notifications/cancelled` before the call's answer. Not run: the image suite and `--test
serve` and `--test journal`, whose legacy sessions declare no elicitation.

### The TESSERA session's observation 5 (2026-11-26 00:00)

A second bounded look. On a binary over main 36b353d3, in a workspace opened with `client`, the
first `define_class` with `newVersion: true` of a value class an earlier session's workspace wrote
last, on the base `describe_class` answered, was answered at once `approvalExpired` — "the
approval this retry carries is unknown, used or expired, or another call's" — though the model
had made no retry; the same call sent again was written.

**The cause, in the endpoint.** `approvalExpired` comes only from a request whose params carry a
`requestState`: the model never writes one, so Claude Code's runtime had asked by the 2026-07-28
round trip — the first attempt answered `input_required`, its retry carrying the state — and the
retry was taken for another call's. `McpApproval >> matches:` compared the arguments as `Json
render:` wrote them, and `Json render:` writes a Dictionary's members in its table's order, which
hangs on the order the keys were added in where two collide. Among `define_class`'s arguments
`base` and `definition` collide: of the 120 orders of `workspace`, `package`, `definition`, `base`
and `newVersion`, 60 render one text and 60 another (`save_method`'s five or six keys collide in
no order). A retry whose client sent the same members in another order — RFC 8259: an object is
an unordered collection — was refused, and the approval consumed. **Fixed:** an approval keeps,
and `matches:` compares, the arguments' canonical text (`McpApproval class >>
canonicalTextOf:`: every object's members in the order of their keys, at every depth). Test:
`McpEndpointTest >> testARetryWhoseArgumentsComeInAnotherOrderIsTheSameCall` — B's
`define_class` with `newVersion` over A's class, its retry sending `base` before `definition` —,
which fails without the fix with the observation's text.

**For the administrator's Claude Code session** (outside the repository): with `--trace-file` on
the plugin's server, a `define_class` that asks (a class another session wrote, the 2026-07-28
revision): whether the retry's `arguments` hold the same members as the first attempt's, in
another order — the reading above — or other content, which `approvalExpired` would still refuse.
Checks (2026-11-26 00:02): `Mcp-Server` under the reference and the parallel executor (116 each,
0 failed).

### After the review (2026-11-26 00:05)

The review of the first two commits asked for nothing before the merge and found one older bug,
which the coordinator wanted closed for 0.6.0 beside observation 5, since it can misattribute an
approval.

- **m1 (confirmed by the reviewer's probe over stdio: `SIGKILL`, no cancel, the same id), older
  than the slice: a dead child's question.** A child killed while its approval's question waited
  left the client's dialog open, and the new child numbered its questions from 1 again, so its
  first was `manytalk-approval-1` too: a late answer to the dead child's dialog was taken
  (`takeClientResponse:session:`, scope `#stdio`) as the answer to the new question. Now a
  question's id carries a part that is its endpoint's alone (`McpEndpoint >> requestPrefix`, 16
  hex digits of entropy, `manytalk-approval-<prefix>-<n>`), and the supervisor's `child_gone`
  answers the ids of the questions the dead child left open, which `restart` withdraws toward the
  client (`notifications/cancelled`, reason "the image crashed: nothing was written",
  `withdrawal_line`) before the held calls are answered. Over HTTP a question travels on its
  call's stream, which the tracker does not read, and the stream ends with the call's `restarted`
  answer; the new prefix keeps a late answer from deciding another question there too. Tests:
  `tests/supervisor.rs`' `a_question_the_dead_child_left_is_withdrawn_and_its_late_answer_taken_for_no_other`
  (a kill with a question open, the withdrawal, the new child's first question under another id,
  the late `replace` taken for none of it: the new question declined by its own `keep`), and the
  unit test below.
- **m2 (plausible): the hold had no bound of its own.** A request of the image's that nobody
  answers or withdraws holds the deadlines at most `SERVER_REQUEST_HOLD`, the approval's ten
  minutes and a minute (`Tracker::hold`, each request kept with when it was sent). Unit test:
  `an_open_question_holds_the_deadlines_for_a_bounded_time_and_a_dead_childs_are_withdrawn`.
- **n1: the documents said the client's dialog closes.** Nobody checked that Claude Code honours a
  server's cancel of its request, so the CHANGELOG, the guide, the class comment and the method's
  say what the image does — it withdraws its request; a client that honours the cancel closes its
  dialog. **A step for the administrator's session** (outside the repository), beside the one
  above: an approval's question in the legacy era left unanswered until it expires (or answered
  in the browser page): whether Claude Code's dialog closes at the image's
  `notifications/cancelled`.

Checks of the fixes (2026-11-26 00:06, the Mac): `Mcp-Server` under the reference and the parallel
executor (116 each, 0 failed); `manytalk`'s supervisor unit tests (14), `--test supervisor` (19;
the new one fails with the old ids: `manytalk-approval-1` twice), `--test mcp` (18) and `--test
serve` (40); clippy for `manytalk` with its tests, rustdoc, rustfmt; `manytalk lint corpus`;
`tools/docs_check.py`; `tools/cli_doc_check.py`.

## Implementation notes of slice WS-K47 (2026-11-27)

On branch `ws-k47` from main 95ff2b6a, the Mac and the administrator's Windows machine (builds and
tests only); begun 11:50, these notes 12:00. WS-MV9's re-check, n3: once m2's bound has passed,
`Tracker::hold` deleted the question from its record without a word. The client was not told,
and a late answer to it went on to the image: taken for nothing where the image had forgotten its
approval, but as the user's answer where it still held it — the case the bound exists for, an
image that withdrew nothing —, though the client may have closed its dialog.

**Built** (as amended after the review and its re-check, below). `Tracker::hold` answers the ids,
as JSON text, of the server's requests it dropped at that call, each once; the bound is the limit
`hold` (`Limits::hold`, `SERVER_REQUEST_HOLD` by default and never tripled in a debug build, set
by `MANYTALK_SUPERVISOR_LIMITS` for the tests alone). For each, `Parent::serve` withdraws it toward
the client as `restart` withdraws a dead child's (`withdrawal_line`, reason "the image kept this
question open for 660 s: nothing was written"), writes one line to standard error naming its id
(`… got no answer and no withdrawal within 660 s; withdrawing it toward the client`), and answers
it to the image (`withdrawn_answer_line`): a JSON-RPC error response to the question's id marked
as the supervisor's — code -32099 (`WITHDRAWN_CODE`, implementation-defined) and data
`{"withdrawnBy":"supervisor"}` —, message "the client gave no answer within 660 s: the
supervisor withdrew the request". The image reads the mark (`McpEndpoint >>
isSupervisorWithdrawal:`, from `takeClientResponse:session:`, which clears the request first, so
it sends no cancel of its own) and forgets the approval as an expired one (`timeOut:for:`: dropped
`#expired`, withdrawn from the page) and answers the call it held `approvalTimedOut`, "the user
did not answer the approval: manytalk mcp's supervisor withdrew its question past its bound, and
nothing was written", where otherwise a living but stuck image would hold the call until the
client's own limit. Any other error response of the client's, the same code without the mark
among them, is still a no, `declined`. The dropped ids are kept as withdrawn:
`Tracker::client_line` answers what becomes of a client's line (`ClientLine`), and every response
to a withdrawn id is `Withdrawn` — kept from the child and said on standard error (`… which was
withdrawn, is taken for no question`) —, since the cancellation page of revision 2025-11-25 has
whoever cancels a request ignore its later responses and the parent cancelled it for the image.
An id the child sends again in a request of its own is that request's, whose answer the child
takes, and `child_gone` forgets the set: a new child's requests are its own whatever their ids,
and a late answer after a restart reaches it and is taken for no question of its own (its
approvals' ids carry m1's prefix). Over HTTP the tracker reads no question (m1's note): the hold
drops none there, and nothing changes.

**Tests.** Beside m2's,
`supervisor::tests::a_question_past_the_bound_is_withdrawn_and_its_late_answer_taken_for_none`,
`hold=2` on the tracker's clock and no real wait: two questions, each dropped once at its own
bound, the deadlines running again only after both with the time held added back, the
withdrawal's line and the image's answer, every answer to a withdrawn id taken for none (a copy
too), an id asked again handed on, and the set forgotten at `child_gone`. `tests/supervisor.rs`'
`a_question_past_the_hold_is_withdrawn_its_call_timed_out_and_its_late_answers_taken_for_none`
runs the parent's side through the binary and its pipes under `hold=3`: B's save over A's method
asks, and three seconds or more after the question's call the client reads the withdrawal with
the reason the parent writes and the save's answer `approvalTimedOut` naming the supervisor (the
approval itself lives ten minutes), standard error names the question, two late `replace`
answers are each said to be taken for no question, and A's method reads as A wrote it.
`McpEndpointTest >> testTheSupervisorsWithdrawalOfAQuestionTimesItsApprovalOut` reads the image's
side: the marked error times the approval out (nothing written, the page's list empty, no cancel
of the image's), and the same code without the mark is declined. Removing the withdrawal's write
or the image's answer fails the leg (checked by hand, never committed); whether the late answers
would reach the image is seen in the parent's line alone, since an image that took the parent's
answer ignores any later one.

**Checks** (targeted): on the Mac (11:58), `manytalk`'s unit tests (139, the supervisor's 15),
`--test supervisor` (20) and `--test mcp` (18); on the administrator's Windows machine (11:59),
the supervisor's unit tests (15) and `--test supervisor` (19; the hung child's test is POSIX's),
m1's withdrawal through Windows' pipes among them; at 14:05 clippy for `manytalk` with its tests
for macOS and `x86_64-pc-windows-msvc`, rustdoc for both, rustfmt, `tools/docs_check.py` and
`tools/cli_doc_check.py`.

### After the review (2026-11-27 14:20)

The review asked for the merge with one should-fix and four notes, all taken:

- **The parent's wiring was untested**: removing the gate on a client's line or the withdrawal's
  write passed every test, and the unit test read a reason string it had built itself. The limit
  `hold` and the binary's leg above test it.
- **The block held once**: a second copy of the late answer reached the image, which may still
  hold the approval. A withdrawn id stays blocked until the child asks it again or is gone.
- **The image was never told**: a living but stuck image held its call until the client's
  limit. The parent's error response ends it as declined.
- **The unit test's deadline check** passed whether or not the held time was added back; it reads
  `past + call - 1 s` as not overdue now.
- **The documents**: the CHANGELOG said the supervisor hands a late answer to no image, which a
  restart's new image contradicts; the rustdoc of `withdrawal_line` and `server_requests` now says
  what they do.

**The slice's item 2** (the measuring build `placement`, ADR-025 H.4): on main both of 2026-11-22's
failures had gone with WS-FC1 (`SharedHeap`'s `repr(C)`, and 76a0d358 for `--all-features`' E0308),
as WS-K37 read (ADR-032's notes): `cargo clippy -p mt-heap --features placement --all-targets` and
`cargo clippy --workspace --all-features --all-targets` are clean on macOS and the build's offset
test passes (2026-11-27 13:16), so nothing changed.

Checks of the fixes (the Mac, 14:21 to 14:23): `manytalk`'s unit tests (139, the supervisor's
15), `--test supervisor` (21, the binary's leg among them) and `--test mcp` (18); clippy for
`manytalk` with its tests for macOS and `x86_64-pc-windows-msvc`, rustdoc for both, rustfmt,
`tools/docs_check.py`, `tools/cli_doc_check.py`. Not run again on the administrator's Windows
machine: no code with a Windows arm changed.

### After the re-check (2026-11-27 14:37)

The re-check asked for the merge with one should-fix and two notes, all taken:

- **The supervisor's answer made the image say the user declined**: the -32000 error was any
  client's error to the image, a no, so the held call was answered `declined`, "the user kept the
  other version", recorded as decided by the dialog, though the user had answered nothing and K.4
  calls an unanswered approval `approvalTimedOut`. The answer carries the supervisor's mark now
  and the image times the approval out with a text of its own; any other client error keeps its
  meaning.
- **The leg's `>= 2 s`** could fail where the test read the question late under load: it measures
  from before the question's calls, where the bound guarantees 3 s.
- **`hold` is for the tests alone**: `docs/use/cli.md`'s row says so and that a shorter one changes
  how approvals behave.

Checks of the fixes (the Mac, 14:37 to 15:41, waiting out WS-SC1's holds): `manytalk lint
corpus`; `Mcp-Server` under the reference and the parallel executor (125 each, 0 failed, the new
`McpEndpointTest` case among them); `manytalk`'s unit tests (139), `--test supervisor` (21) and
`--test mcp` (18); clippy for `manytalk` with its tests for macOS and `x86_64-pc-windows-msvc`,
rustdoc for both, rustfmt, `tools/docs_check.py`, `tools/cli_doc_check.py`.

## Implementation notes of slice WS-K45 (2026-11-27)

Two halves of what WS-K42 left: the browser's protocol had `code.definePackage { …, redefine: true
}`, which the page never sent, so a user could not edit a package on the page; and WS-MV5's
`adopt_changes` and the page's Load from disk… took changed class and method files in but left a
changed `package.st` to a restart (WS-K42's point 6, WS-MV5's reading 7), 0.6.0's known limit "a
package's record is not taken in from disk". No decision of the administrator was needed. Briefed
2026-11-25, begun 2026-11-27 11:50 on main 95ff2b6a; these notes 12:16.

**The form: Edit package…** (`web/mt-browser.js`; ToolSession).

- *The page.* The packages' menu has **Edit package…** after New package…. It opens the package
  pane of New package… in an edit mode on the selected package's record, read by a new read
  operation, `code.package { name }` — `{ name, requires, comment, temporaries, classVariables,
  classes, kernel, kernelText?, state }` (`ToolSession >> packageRecord:id:`) —: the name read-only,
  the requirements and the comment editable, **Save** in Define's place. Save sends
  `code.definePackage { name, redefine: true, base, requires, comment }`, `base` the record the pane
  read, `{ requires, comment, state }`; the status names the requirements and the files written,
  `noChange` said as such. The pane's base is read again after a save (`code.package`), so that the
  next Save names the record it made.
- *The base.* `redefinePackage:args:id:` compares the record's requirements and comment with the
  base's (`package:isAtBase:`, a missing comment the empty one, as a class pane's) and, where they
  differ, answers `stale { requires, comment, state }` with theirs
  (`replyPackageStale:name:record:`);
  then it applies the redefinition expecting `{ 'package <name>'. state }` in the manager's turn
  (`packageBaseOf:name:`, the expectation list's entry an MCP write carries), so that a change
  between the session's comparison and the turn is refused `stale` too. A package removed since is
  `stale { removed: true }`. Without a base nothing changed: the MCP endpoint sends none, its own
  base checked and expected before (WS-K42), and a page that names none redefines as WS-K42 built.
- *A stale base on the page* opens the compare view (`#openPackageConflict`), a third kind beside
  the method and the class: base, theirs and yours as `packageText` writes a record (the
  requirements on one line, the comment after a blank one); **Keep mine** saves on theirs as the
  base, **Take theirs** fills the pane with theirs and keeps yours for **Put mine back** (the pane's
  own button), **Merge** takes theirs as the base and leaves yours to edit. A package removed since
  closes the pane with a sentence (New package… defines it again): there is nothing to compare.
- *The refusals* are the manager's own texts, shown as every refusal is (`refusalText`): "the
  package 'P' would require the unknown package 'Q'", the cycle named; under a project a package of
  the kernel is refused `kernel` (B.5) — and the entry is disabled before that: under a project
  `code.packages`' entries carry `kernel` (`ToolSession >> packages`; the MCP endpoint's
  `list_packages` drops the key, its `origin` saying the same), the page keeps the kernel's names
  (`#kernelPackages`) and `menuEnabled` refuses `editPackage` for one of them and for
  `(unpackaged)`, `menuReason` giving the disabled entry its title ("… is a package of the kernel:
  under a project its record is the release's and is never changed (ADR-035 B.5)"). A
  `package.st` changed on disk refuses the save `conflict` until Load from disk… takes it in.
- *The writer* is the tab's, `browser session N`, as for its other changes: the session's `writer`,
  which WS-K42's n3 test (`testATabsPackageRedefinitionIsRecordedAsItsOtherChanges`) checks over a
  durable session; nothing new was needed.

**The disk path: a `package.st` taken in.**

- *The reader.* `ClassDefinitionReader class >> readPackage:` reads a `package.st`'s text — the
  mirror of `mt_syntax::tonel`'s `parse_package` and `package_header`, its checks in their order and
  their messages (a missing `#name`, a package requiring itself, the `#requires` list's and the
  policies' errors, `#globals` of the wrong shape, the comment given twice, a key given twice, text
  after the header) — into `{ name. requires. comment. temporaries. classVariables. others }`,
  `others` the `#globals` and every key the reader does not interpret, as data.
- *The poll* (`SourcesWriter >> packageTargetsOf:base:disk:`) compares a `package.st` as the record
  it declares where its texts read (`SourcesWriter class >> partsOfPackageText:`,
  `package:hasParts:named:`): a disk version that differs from its base in its formatting alone is
  no change, and the file its base again; one that declares the image's record — the name, the
  requirements, the comment, the policies, its `#globals` and other keys its base's — is the image's
  version; otherwise it is the target `package <name>`, of state `both` where the record changed in
  the image since the base, published once as `packageOnDisk` as before. A text that does not read
  is compared as text, as before WS-K45: it differs, and its adoption says why it is not taken in.
- *The adoption* (`ToolSession >> adoptPackage:path:application:`, from `adoptTarget:path:` under
  `code.loadFromDisk`'s writer `disk`): the disk's requirements and comment as one `PackageManager
  apply:` of `PackageDefinition redefining:requires:comment:` — WS-K42's change, through the same
  manager's checks — so that an unknown requirement and a cycle are refused before effect with the
  manager's text, reported under `refused` and the file left `remaining`, never half applied;
  `#noChange` counts as taken in. Packages come first in a load's order (`orderedForLoad:`), before
  the classes. `adopt_changes`' dialog says what is taken for a package target
  (`McpEndpoint >> wordsOfAdoptingPackage:`): "its requirements and comment are taken, a
  redefinition of the package — left as it is, and said so, when they name a package the image
  does not hold, make a cycle or change what only the build reads (the policies, `#globals`)"; its
  description says a `package.st` is taken in too (`McpTools`, the plugin's generated files).
- *Not taken in*, each with its sentence and the file left differing: a `package.st` that does not
  read (the reader's message), one naming another package than its directory, one whose policies
  differ from the record's or whose `#globals` and other keys differ from its base's (the build
  reads those; a running image keeps them), under a project one of the kernel's (B.5), and a package
  added or removed on disk (below).

**A package added or removed on disk stays as it was before the slice.** Read from the code paths
and stated in the refusals' texts:

- *Added* — a package directory with its `package.st` new on disk, for a package the registry does
  not hold. The poll lists the `package.st` as the target `package <name>` of state `disk` (no base,
  no image record); its adoption is refused ("no package named … in the image: a package added on
  disk is not defined from disk …"); its class files are refused at their adoption by the manager
  (`notFound`: "a class is created into a package the image has"); and while the `package.st`
  differs, a definition of the package through the tools — New package…, `define_package` — is
  refused `conflict` like any write of a file changed on disk (`refusalForTargets:`). A restart from
  the files builds it.
- *Removed* — the `package.st` gone (its directory removed, say). The poll lists the target with no
  disk version; its adoption is refused ("… stays in the image, its record's writes refused while
  the file is gone …"), the package staying in the registry; class files removed with it are taken
  in as the classes' removals; the package's redefinition and removal through the tools are refused
  `conflict` while the file is gone. Putting the file back, or a restart from the files, ends it.

**For WS-MV10** (a read-only process taking writing over, K.7), which calls the disk path: the entry
points are unchanged. The browser's Load from disk… sends `code.loadFromDisk { files: [{ path, hash,
keep? }] }` with each file's `path` and `hash` as `code.diskChanges` answered them (`hash` null for
a file gone) and `keep` the keys of targets changed in both whose image versions stay;
`adopt_changes { workspace, paths?, keep? }` asks the user and then sends the same
`code.loadFromDisk`
(`McpEndpoint >> adoptChanges:`). A `package.st` among the files needs nothing more from a caller:
its target's key is `package <name>`, and `keep` may name it (the image's record is then written
over the file, `SourcesWriter >> syncTarget:`, as before).

**Readings, each with its reason.**

1. *The stale base answers `stale`, not `conflict`.* The brief's "a stale base answers `conflict`"
   reads as K.3's conflict, the compare view's case: the class pane's stale save is `stale` with
   theirs, and `conflict` is K.7's tag for a file changed on disk, which the form meets too and
   shows as such.
2. *A read operation of its own* (`code.package`), not the record in `code.packages`' entries: the
   form's base is what it read when it opened, and the list is read at other times; `code.packages`
   gained `kernel` alone, under a project, for the menu, which must know before the form opens.
3. *The compare view, not a reload,* for the form's stale save: the form holds unsaved text, which a
   reload would lose; the compare view's three buttons and the undo work on the record's text as on
   a class's header and comment.
4. *The base's state as text* (`PackageManager stateTextOf:`) goes to the page and back, as a class
   pane's `state` does, so that the manager's turn compares exactly the state the form read; the
   requirements and the comment beside it are compared by the session first, so that a refusal there
   carries theirs.
5. *Formatting is no change.* Comparing `package.st` texts as before WS-K45 counted a hand-formatted
   file as changed in both whenever its formatting differed from the image's rendering; read as
   records, only a changed record counts. A class header keeps WS-MV5's reading 8 (its rendering).
6. *The policies and `#globals` are the build's*: a redefinition keeps the record's policies
   (WS-K42), and the image holds no `#globals` in a record, so a `package.st` changing them is not
   taken in rather than half taken in.
7. *A `package.st`'s comparison is keyed on its package's record*, found by the slice's first
   run: WS-MV5's review keyed a file's comparison by its hash, its base's and the
   code-modification epoch, and a package's record changes advance no epoch, so the cached targets
   outlived the record's redefinition — the adoption found its target still remaining, and a record
   changed in the image stayed `disk` rather than `both`. The slice first compared a `package.st`
   at every poll; since the review (2, below) its key is the record's state
   (`SourcesWriter >> comparisonKeyOf:epoch:`, `PackageManager stateTextOf:`); a class or extension
   file keeps the epoch.

**Tests.** `ClassDefinitionReaderTest >> testReadsAPackageStAsTheRustReaderDoes` (tonel.rs's
`reads_extensions_and_packages` and the policy tests' reads, package_header's twelve refusals with
their messages); `SourcesWriterTest >> testAPackageStIsComparedAsTheRecordItDeclares` (another
formatting no change and the file its base again, a comment edited on disk the target of state
`disk`, announced once as `packageOnDisk`, the record changed in the image too `both`, a text that
does not read differing as text); `ToolSessionTest >>
testAPackageFormReadsTheRecordAndAStaleBaseIsRefusedWithTheirs` (`code.package`, a redefinition on
the base, the same base again refused `stale` with theirs, Keep mine on theirs, a state the turn
refuses, a mistyped base, `notFound`, a removed package `stale { removed }`),
`testUnderAProjectTheKernelsPackagesAreMarkedForTheForm` (`kernel` in `code.packages` and
`code.package` under a project, none without) and
`testAPackageStChangedOnDiskIsTakenInAsARedefinition`
(the redefinition refused `conflict`, `code.diskChanges`' target, the adoption under the writer
`disk` writing nothing, another formatting no change, an unknown requirement and a cycle refused
with the manager's texts and the file still listed, a removal on disk not taken in);
`McpEndpointTest >> testAPackageStChangedOnDiskIsTakenInOnTheUsersYes` (`define_package`'s
redefinition refused `conflict`, `adopt_changes`' dialog naming the target and what is taken, the
record the file's on adopt and nothing diverged, an unknown requirement reported and left untaken);
`tools/tests/test_browser_check.py`'s `MenusMirrorTest` (`editPackage` enabled and its reasons,
`packageText`, the page's lines) and the browser check's `--edit` step 1b (`edit_package_steps`:
the pane on the record, a save read back, an unknown requirement refused with the manager's text,
the second tab's change under the first tab's edit compared, Take theirs, Put mine back and the save
over theirs) and the `--disk` leg's package step (`disk_package_steps`: a package defined, its
`package.st` edited in the scratch directory, the bar naming its target, Load from disk… taking it
in, one naming an unknown requirement refused with the manager's text, the dialog left open and the
record as it was, the file put back and nothing differing).

Checks (the Mac, 2026-11-27 14:14; targeted, no timed runs, every build and test started only while
no
`MEASURING` or `QUIET-WANTED` was held; the integrator's batch runs `scripts/check.sh`):
`Web-Tools`, `Web-Server`, `Mcp-Server`, `Kernel-Tests`' `PackageManagerTest`, `PackageTest`,
`SystemChangeNotifierTest`, `CodeRegistryTest` and `ClassDefinitionTest` and
`Kernel-Compiler-Tests`' `ClassDefinitionReaderTest` under the reference and the parallel
executor (521 each, 0 failed); `manytalk lint corpus`; `web/embed.py --check`;
`tools/tests/test_browser_check.py` (105); the browser legs `--edit`, `--menus` and `--disk` on
throw-away servers (`--port 0`), each stopped by its stop line; `cargo test -p manytalk --test
mcp` (18); `tools/plugin_check.py` (10 of 10, its generated files written); `tools/docs_check.py`.
No Rust changed.

### After the review (2026-11-27 14:36)

The independent review found the slice mergeable and asked for three fixes, two nits and one bug
older than the slice; all six are made.

1. *Two `package.st` files of one load whose requirements turn round* — on disk A requires B and B
   no longer requires A, where the image has B requiring A — were taken in in path order, A's
   meeting the registry of its moment and refused as a cycle the files do not have. A refused
   package's record is now tried again once the rest of the load is in, round after round while a
   round takes one in (`ToolSession >> retryPackagesIn:refused:`); a refusal of another kind is met
   again, nothing changed. `ToolSessionTest >>
   testPackageStsOfOneLoadAreTakenInWhateverTheirOrder` (the turned pair, then a `package.st` and a
   class file of its package in one load).
2. *A differing `package.st` was compared at every poll* (reading 7's first form), and the host
   hands over at most 16 files' texts a poll in path order: enough differing `package.st` files
   would have starved every later file for good. Its comparison is now kept as a class file's is,
   keyed on its package's record (`SourcesWriter >> comparisonKeyOf:epoch:`), so that it is compared
   again once the record changed and not otherwise. `SourcesWriterTest >>
   testADifferingPackageStStarvesNoLaterFile` (one text a poll: the class file after the
   `package.st` compared at the second poll, the `package.st` again once its record changed).
3. *A stale save of a removed package* closed the pane and dropped the typed text. It now keeps it,
   as a class pane does: the compare view shows theirs absent; Keep mine defines the package anew
   (New package…'s `code.definePackage`), Take theirs closes the pane, Merge makes the pane New
   package…'s with yours in it.
4. *Another writer's change of the package the form shows* (nit) left a clean form unread and a
   changed one unmarked: a clean form is read again (`code.package`) and says who changed it, a
   changed one opens the compare view, a removal closes a clean form (`#afterPackageChange`), as a
   class pane's notices do.
5. *A changed form left* (nit) — another item chosen, the page reloaded — lost its text: the text is
   kept for the tab at each keystroke (`manytalk.browser.unsavedPackage`) and back over the base it
   was typed on at the next Edit package… of the package, Save comparing it if the record changed
   since; leaving the pane says so.
6. *A file back at its base on its own* — a hand edit undone, a checkout back — published nothing
   since WS-MV5, so the page's bar of files changed on disk kept naming it, and Load from disk…'s
   "Nothing differs" left the bar shown. The poll now publishes each target it had announced once
   more, its disk version the base's (`SourcesWriter >> forgetReturned:`: a page reads its bar
   again; a workspace told of the change hears it went), and the dialog's "Nothing differs" reads
   the bar again. A file taken in is forgotten without a record, as before. `SourcesWriterTest >>
   testAFileBackAtItsBaseIsAnnouncedAsGone`; the `--disk` leg's put-back checks the bar hidden
   beside `code.diskChanges`.

Checks of the fixes (the Mac, 2026-11-27 15:39; no timed runs, each started only while no
`MEASURING` or
`QUIET-WANTED` was held): the same packages under the reference and the parallel executor (524
each, 0 failed); `manytalk lint corpus`; `web/embed.py --check`;
`tools/tests/test_browser_check.py` (105); the browser legs `--edit`, `--menus` and `--disk` on
throw-away servers, each stopped by its stop line; `tools/plugin_check.py` (10 of 10);
`tools/docs_check.py`.

## Implementation notes of slice WS-K46 (2026-11-27)

Three follow-ups of 0.6.0's gate, all in the corpus: WS-SL1's slower `code.classes` with retired
versions linked, WS-SL1c's forged package records, and the fx review's m2 on WS-K44b's short
check. No decision of the administrator was needed. Begun 2026-11-27 11:50 on main 95ff2b6a;
these notes 14:26.

**1. The retired versions kept apart for the listings** (ADR-021 C.5's amendment, which this slice
adds). `code.classes` walked every linked class of the image (`ToolSession >> linkedClasses`),
selected the package's, and for every class of a name linked more than once asked `PackageManager
versionOf:`, a request a class; a package where a session had redefined classes was listed slower
with every version, and WS-SL1 timed Web-Tools at 39 ms, then 120 ms with 32 retired versions.

- *The retired index*, `PackageManager`'s (`retired`, `retiredEpoch`, `retiredBuilds`): by package
  (a Symbol, nil for the classes declared at run time without one), every retired version — a
  version a new one replaced, a removed class, a class declared at run time and never bound — as a
  row read once — `{ class. name. superclass. kind. category. version. identityHash }`
  (`PackageManager class >> retiredRowOf:version:`, from the class's own state, as WS-K44's
  readers read it) —, when the manager retires the class, or, for a class a walk found, at its
  package's first listing after the walk (`rowsOfPackage:`), so that a walk reads no more of a
  class than whether its name is bound to it and its package. A retired version changes no more
  through the tools (C.5), and a change made to one directly advances the epoch, so the row stays
  its class's.
- *Its rule is the selector index's* (ADR-022 J row 7): one walk of the linked classes at the first
  query of a session, bracketed by the epoch and repeated at most `walkAttempts` times
  (`buildRetiredIndex`); kept in place at every change the manager applies —
  `index:retiring:afterAdvancing:from:` enters a removal's class and the version a new one
  replaced, and accounts for every other change's advances, as `index:afterAdvancing:from:` does
  for the selectors —; built again by the next query after any advance the manager did not make
  (`validRetiredIndex`). That walk is the only one that visits a retired version.
- *The requests* (`serviceProtocol` gains three): `classesOfPackage:` answers a package's `{ held.
  live. retired }` — whether the registry holds it, its live classes from the global table
  (`classesInPackage:`) each with its version, and its retired rows, copied —; `packageCensus`
  every package's `{ package. live. retired. held }`; `retiredIndexBuilds` the walks, for the tests.
- *The tools.* `ToolSession >> classes:id:` (the browser's classes pane, MCP's `list_classes`) makes
  the live classes' entries by reading them (`classEntry:version:`) and the retired versions' from
  their rows (`retiredEntryOf:`); `code.packages` counts from the census; `code.findClass` walks the
  global table instead of every linked class less the retired ones (the same classes).
  `namesLinkedMoreThanOnceAmong:` and `classEntry:duplicated:` are gone. Should a request fail —
  inside a transaction — the session reads the same by its old walk, every version 1, as its
  requests' fallbacks answered before.
- *What stays* (C.5): the answers are unchanged, a retired version listed with its mark, version
  and `identityHash`; the retired classes stay linked under their superclass, so that `Behavior
  methodsHoldingBindingsNamed:` and the code tools still find the methods bound to them (WS-K43);
  `classNamed:identityHash:`, which reaches one retired version for `code.class`, `code.protocols`
  and `code.source`, still walks, a lookup rather than a listing; so does `code.export` of a
  package, the rare operation.
- *Tests, by counting.* `ToolSessionTest >>
  testAListingVisitsTheLiveClassesAloneHoweverManyRetiredVersions`: a package with two live classes
  and ten retired versions (eight replaced, two removed of one name), listed as C.5 lists it — the
  names, versions 1, 9 … 1, 1, 1, the marks, the hashes —, while `ToolSessionCountingFixture`, a
  `ToolSession` that counts, sees two classes read, ten rows copied and no walk of the linked
  classes, and `retiredIndexBuilds` stays as it was; `code.packages` counts the twelve the same way;
  the retired versions are still linked; a class removed behind the manager's back (`Smalltalk
  removeKey:`) is listed retired by the next listing, whose query walks once, and the one after it
  walks no more. `PackageManagerTest >> testTheRetiredIndexIsMaintainedAtEveryChangeOfTheManager`:
  a definition, two new versions, a header change and a removal, every row and census exact, no
  walk.

**2. A package's name from the manager's records alone; the category's lookup by its
candidates.** WS-SL1c found a test forging a `#packageDefined` under a fresh name each seed: the
notifier's registry kept every name (`CodeRegistry >> notePackagesOf:`), and
`packageOfCategory:`, which every extension method's record asks, walked them all. ws-fxd fixed the
test with a matching `#packageRemoved`; the behaviour stayed.

- *The narrower rule.* Of the two the brief offered — a name kept where `PackageManager` knows
  the package, or where the record is the notifier's own —, the slice takes the narrower: a record
  of a package kind (`#packageDefined`, `#packageChanged`, `#packageRemoved`) is taken only from
  `PackageManager`'s own turn (`PackageManager isApplying`, told in `SystemChangeNotifier class >>
  notify:`, the notifying process), and refused with `InvalidArgument` from any other. The manager
  is the one producer of such records (`publish:for:`), and its registry holds a package when it
  announces the definition and no longer when it announces the removal, so every name the
  registry keeps is a package the manager knows. Asking the manager from the notifier's turn would
  not do: the manager's turns ask the notifier (`lastChangeEpochOf:side:selector:`), and the two
  would wait on each other. What stays, MV6's boundary (D149): a record sent to the service past
  its class side names whatever its sender writes into it.
- *The lookup.* `packageOfCategory:` looks up the category's candidates alone — the text after the
  star, then each prefix of it that ends before a hyphen, longest first, up to the first known
  (`knowsPackageNamed:`) —, as many as the category has hyphens and one more; the names are a Set
  of Strings, so that no candidate is made a Symbol. Its answer is the walk's, the longest known
  name that fits.
- *Tests.* `SystemChangeNotifierTest >> testAPackagesNameComesFromTheManagersRecordsAlone`: a
  forged definition, and a forged removal and change of `SUnit`, are refused; a method under the
  forged name's extension category belongs to its class's package, one under `*SUnit-probes` still
  to `SUnit`; a real definition through the manager names its package, a real removal no more.
  `testOnlyARecordOfTheNotifiersOwnIsTaken` asserts the refusal and forges, for its writer, a
  `#globalBound` that covers no advance, under one name every seed. `CodeRegistryTest >>
  testAnExtensionCategorysPackageIsLookedUpByItsCandidatesAlone`: with three hundred names more,
  `CodeRegistryCountingFixture` sees two candidates asked for `*K46Many-Deep-probes`, one for
  `*Kernel-Tests`, three for an unknown `*K46None-a-b`, none for a category that is no extension's,
  and every answer equals the walk's.

**3. The short check's three paths** (the fx review's m2). Every one of the 35 rows now checks
the source written — both methods' chunks in the class's file, read from the file text the check
had already —, and each of the six short tests takes its rows at once through the other two
(`assertANewVersionFollowsNone:in:package:files:`): one class whose class side defines all of
them, as `testTheMetaclassOfAClassWithOverridesIsReadAndChangedAsItsOwn`'s seven, read back
(`code.source`), the journal's record — `PackageManager stateTextOf:` of the class (its
superclass, instance and class variables, nothing of an override's lie) and of its method —, and
a new version with an instance variable more, the old version's methods, every override among
them, recompiled into it and its file rewritten. A row that misleads one of those paths fails its
test, which names its rows. The first form, a new version and the two prior states for every
row, made the six short tests about 2.2 s longer (6.9 to 9.1 s, main's corpus and the slice's
alternately on the same binary, the shared Mac under load, no lock); the form kept costs about
1.5 s (6.5 to 8.1 s), the twelve tests 13.4 to 14.7 s under the reference executor and 12.6 to
14.0 s under the parallel one (the fastest of alternate runs; WS-K44b's 11.9 s were measured on a
quieter machine, main's corpus taking 13.4 s here).

**Checks** (the Mac, targeted; no timed runs — the table's readings above are the runner's own
times of ordinary runs on the shared machine, not under the measuring lock): `System`,
`Kernel-Tests`, `Web-Tools`, `Web-Server` and `Mcp-Server` under the reference and the parallel
executor (1 441 tests: 1 424 passed, 17 skipped, 0 failed, each); `manytalk`'s `--test mcp` (18
passed); `manytalk lint corpus`; `tools/docs_check.py`. Nothing under `web/` changed.

### After the review (2026-11-27 15:48)

The independent review (its list of 15:35): mergeable after should-fix 1; it could run nothing,
the measuring lock being held, so the fix round ran the targeted suites.

- **1 (should-fix): the counting tests counted the session, not the manager.** `rowsOfPackage:`
  could have stopped keeping the rows it read and both tests passed. `PackageManager` now counts
  the retired rows it reads (`retiredRowsRead`, a request), and the tests assert it: three for the
  manager's three retirements and none for the listings and the census after them; none for the
  counting listing; eleven at the listing after a removal behind the manager's back (the walk
  entered the package's eleven retired classes) and none at the listing after it.
- **2 (should-fix): `index:afterAdvancing:from:` marked the retired index exact while retiring
  nothing.** A later path that unbinds a class through it would have left the class neither live
  nor retired. The two-argument form now leaves the retired index stale, to be built again by the
  next listing, and every change of the manager says what it retired
  (`index:retiring:afterAdvancing:from:`, nil for a method saved or removed and a header changed
  in place).
- **3: the cost was overclaimed.** A listing walks the whole global table — every bound name,
  about 630 in the kernel image, none of them a retired version —, reads the package's live
  classes and copies its retired rows: its cost does not grow with the retired versions linked,
  but it is not what the package's live classes alone cost. ADR-021's amendment, the CHANGELOG and
  the class comments say so.
- **4: the check by process is a check by process.** `notify:` takes a package's record from any
  code that runs in the manager's turn, and a class-side `initialize`, which `complete:` runs for
  a definition, is the application's code there: it can still notify a forged `#packageDefined`,
  whose name the registry then keeps. So what holds is narrower than the notes above said: every
  name the registry keeps came from a record notified in the manager's turn — the manager's own,
  or one a class-side `initialize` notified while the manager defined its class —, and a test's or
  an evaluation's forged record adds none. Within D143's reading (the guards are against mistakes,
  not against code that sets out to forge) that is left as it is; refusing records while a
  class-side `initialize` runs would take a binding the manager sets around it, and nothing in the
  image forges one there.
- **5: the short check's remaining gaps.** Since the review the one class a test is also listed
  (`code.classes`), its class-side protocol browsed (`code.protocols`) and its subclass link read.
  What stays untested in the short rows, each covered by the six full rows only: a removal made
  again as a replay makes it (`expecting:during:`), a class-side save, a class-side protocol per
  row, the listing and the subclass link per row; and the source written is checked by its chunk
  headers, not its bodies (as the full rows check it). A class-side save and a replay removal on
  the one class a test cost about 1.4 s more for the twelve and were left out.
- **6, 7: the reviewer's identity check, made a test.**
  `ToolSessionTest >> testTheRetiredIndexAnswersWhatAWalkOfTheLinkedClassesFinds`: after nine
  steps, the manager's and behind its back — a definition, two new versions, the first version
  bound again by hand, a removal through the manager, a definition again, `Smalltalk removeKey:`,
  the package removed and defined again, a value class declared without a package (`ValueClass
  named:`), bound by hand and declared again —, `packageCensus` agrees with a walk of the linked
  classes for every package, nil among them (the census's unpackaged path), and `classesOfPackage:`
  for the test's package and nil gives the same objects, the live classes' versions and every
  retired row's fields; about 1.5 s. The reviewer's script itself (`classesOfPackage:` of every
  package at every step) ran on the slice's image with no difference at any of its twelve checks.
- **The short tests' time.** In one process, alternately on main's corpus and the slice's, each
  short test takes about 0.35 s more (1.09, 0.98, 1.27, 1.12, 0.68 s against 1.44, 1.34, 1.62,
  1.44, 0.92 s for tests 2 to 6): the twelve tests about 12.5 s on main and 15.2 s with the slice
  on the shared Mac. The cost is the one class a test, defined with its rows, read, versioned and
  removed (some 14 compiles under a project's sources writer); without its new version the review's
  m2 would stand.

Checks after the fixes (the Mac, targeted, each package a command behind the lock, 15:51), under
the reference and the parallel executor alike: `System` 28 passed; `Kernel-Tests` 1 047 (1 030
passed, 17 skipped); `Web-Tools` 168 passed; `Web-Server` 103 passed; `Mcp-Server` 124 passed —
0 failed anywhere —; `manytalk lint corpus`; `tools/docs_check.py`.

### After the release gate (2026-11-28 07:09; slice WS-K50)

0.7.0's release gate (main 5cdf4452) failed its step 1c on Windows and on the Mac:
`Example20Level0SuffixRecovery>>testTheSuffixIsRecoveredAfterThePublishedBalance`, "schedule
#depositAfterPublishedBalance incomplete: #(#level0Recovered)", under `--level0=broad` in every
leg; the bisect put it at the merge of this slice. The cause is no change of this slice's product
code, and Level 0's rules are unchanged:

- *Not the code.* Onto the corpus before the merge, the slice's `System` changes alone (the
  retired index, the notifier's refusal, the category's lookup) pass; its two counting fixtures
  alone, `CodeRegistryCountingFixture` and `ToolSessionCountingFixture`, with no test using them,
  fail — and so do three empty classes in `Kernel-Tests`, or the unchanged corpus of 5cdf4452
  unpacked at one path rather than another, while two empty classes pass. A layout of the image,
  not a behaviour.
- *The mechanism* (`level0-stats`'s table of one failing run): `interestOn:` has no record, so it
  ran inline; `feeFor:` was the one candidate, its segment read the deposits after the deposit and
  no recovery could follow. A method finds its predictor record in one of the predictor's 512 sets
  of two ways, chosen by its class index and its selector's identity hash — which methods share a
  set follows the image's layout: a class more before this one moves the example's class index —,
  and it is no candidate on a worker whose set holds two other methods' histories
  (ADR-022 H.2, `Interpreter::level0_classify`: "a method the predictor cannot follow is not
  tried"; a history is never evicted, so a suppression is never forgotten by a collision). The
  example's harness, `forgetLedgerPredictions`, installed the two computations again from their
  sources right before the program, so the in-image compiler ran under broader Level 0 there and
  left some 160 records with a history: at some layouts one of them, with another, filled
  `interestOn:`'s set.
- *The fix*, the example's harness alone: `forgetLedgerPredictions` resets the predictor on every
  worker once the actors are idle (`RuntimeDiagnostics resetLevelZeroPredictor`, as `Level0Case >>
  forgetPredictions` does) instead of recompiling, so the program starts with no record but its
  own (18 in the same run, both computations among them). The example's program, its orders and
  its assertions are as they were.
- *The proof*, each over seeds 1..30 under `--level0=broad`: the six layouts found failing —
  5cdf4452 unpacked, and the parent of the merge with three empty classes, with the two fixtures,
  with the fixtures and their tests, with every test file of the slice — fail as the example was
  and pass with the fix; with the old harness and a reset after it they pass too (the predictor's
  state decides, not the layout). Nine further layouts (zero to eight empty classes) pass both
  ways.
- *What `scripts/check.sh` now guards*: its two `--level0=broad` steps run
  `Example20Level0SuffixRecovery` beside `Conformance-LevelZero`, under both executors (some 0.05
  s), at one seed and at the check's own image — so a change that breaks the example under the
  flag at that layout fails the check, where until now only the release gate's stage-8 step ran it
  under the flag; other layouts and the gate's seeds stay the gate's. Since the harness's reset
  the example's two computations meet only the records made after it (some 18), so a layout that
  leaves one of them inline is much rarer than before, not impossible (the known limit the
  CHANGELOG states).
- *What the slice keeps.* Nothing of WS-K46 or of its review changes.

Checks (the Mac, each step behind the lock, 07:09): the example over seeds 1..30 under
`--level0=broad` (both executors, one worker, `MANYTALK_GC_STRESS=1000`), `--level0` and without
the flag (both executors), every run 0 failed; `Conformance-LevelZero` under `--level0=broad`
under both executors (82 passed), and with the example as `scripts/check.sh` now runs it (84);
`System`, `Kernel-Tests`, `Web-Tools` and `Mcp-Server` under both executors (28, 1 047 with 17
skipped, 179, 129; 0 failed); `mt-boot`'s `--test temporaries`; `manytalk lint corpus`;
`tools/docs_check.py`.

## Implementation notes of slice WS-W2 (2026-11-27)

0.7.0's Windows half, a first visit to the administrator's Windows machine, which the
administrator made "available, but not quiet without further notice" (2026-11-27 11:56): builds
and tests only, every time read there data and none a measurement. Begun 14:24 on main 95ff2b6a;
every leg over ssh in a work directory of the slice's own, the repository sent as a git bundle by
scp, each server and probe stopped by its exact pid, nothing left running; a project outside the
user's profile in a folder of the machine's second drive, used from the machine itself. Four
items: the release gate untimed (below, as data), the journal's ACL outside the profile (WS-MC4's
n2), the NTFS tick (WS-MC4's m2) and WS-RJ3's Windows run.

**The release gate on main 95ff2b6a** (`scripts/release-gate.sh --seeds 1000` without
`--with-benches`, as WS-FCH ran it; a fresh clone in the slice's work directory from a full
bundle sent by scp; started detached through WMI 14:26:29 under a limit of six hours, ended
17:29:12, 3 h 03 min, exit 1; 63 workers and 47 test threads, rustc 1.99.1 (58cf8f9c3
2026-10-13); the machine "not quiet" — other slices' tests and this slice's own at low load beside
it —, so its times are data, not measurements):

- *Passed*: step 0 (five builds, 46 s each side by side; the image); the version (8); the statement
  in its six legs and the matrix (3); the baseline present (5, `baseline_check` without
  `--with-benches`); the fixpoint (2: 9 107 methods, 10 255 blocks, 0 differences); the quickstart
  on a fresh clone (6, 310 s; the test lines 125.9 and 131.8 s of 300 for 2 111 tests, nothing
  downloaded); the browser checks (4, 16 of 16 legs, 187 s); the stage-6, stage-7 and stage-8 gates'
  runs and judges side by side (1, 1b, 1c: 8 448, 8 706 and 9 380 s; the soak's 1 053 tests over
  seeds 1..1000 at 63 workers, 923, 971 and 1 006 passed, none failed; the fault-injection soaks;
  the differential checks, 400 workload runs none disagreeing with the oracle; the trace check over
  381 690 events; every stage's rows passing, 300 at stage 8); all 47 of step 1d's parts at 1, 4, 8,
  63 and 127 copy threads — the heap's tests (276 passed), the suite under both executors at each
  count (2 111 tests, 1 981 passed, 130 skipped), GC stress copying and compacting, every aligned
  comparison with the oracle (1 176 collections, every count equal to it), every determinism leg
  including the fixed heap at 20M and both Level 0 forms, the verifying binary's four runs and the
  oversubscription soak (1 053 tests over seeds 1..100, 1 775 s) —; and the archive (9, 11 s, its
  smoke test): `manytalk-0.6.0-windows-x86_64.zip` of 95ff2b6a (main's version is still 0.6.0), 13
  842 466 bytes, SHA-256 `a84371e388a164fc2187c6abcc9f8d8b773e71a5f734327984e66b32382b344c` (local,
  not published). 0.6.0's Windows failures are all gone: the quickstart's limits, the aligned
  comparisons, the fixed heap, the notifier test's budget and the plugin check's scratch.
- *Failed*: step 7 (`scripts/check.sh`, 973 s) alone. Its four lanes passed — every test binary
  side by side (738 s), every clippy and rustdoc, the Python checks, `lint corpus`, the plugin check
  and `Conformance-LevelZero`'s two legs —, and of the binaries that time themselves, each run alone
  afterwards, one test failed: `mt-sched`'s
  `scheduler::tests::timer_thread::the_timer_thread_ends_and_is_joined_with_its_scheduler`
  (Windows alone), at the 60 000 ms case, "the drop ended the thread, joined it and closed its
  timer" (scheduler.rs:6095), so the quiet tail did not run. *Cause, read from the code* (not
  reproduced: the machine became the administrator's quiet one at the gate's end, D158): the test
  drops the scheduler once the timer thread has begun one wait, and asserts at once that the
  timer is gone; but the first deadline's registration signals the timer, so a thread whose first
  wait began before the signal arrived returns from it at once and goes round again, upgrading its
  weak reference to the scheduler. A drop then is not the last: the scheduler is dropped on the
  timer thread a moment later, which by design does not join itself, and the thread still holds the
  timer until it returns. A race in the test, not in the drop; its fix — the assertion waiting a
  bounded time for the timer to go — is `mt-sched`'s, not this slice's. WS-FCH's gate on
  e4f05b34 never reached that phase (its lanes P and I had failed).

**The journal's ACL outside the profile** (J.8; WS-MC4's n2). Read 14:31 with the debug binary
of 95ff2b6a: `manytalk mcp --project` over a copy of `examples/shapes`, an `initialize` and the
end of its input, then every directory's and file's ACL (`Get-Acl`, the SIDs and the SDDL):

| Where | main 95ff2b6a | the slice (f9ce03e5) |
|---|---|---|
| a project in the second drive's folder | `build/journal/` and everything in it inherited the drive root's ACL: the Administrators and `SYSTEM` full control, **every authenticated user modify, every member of `Users` read and execute**; the user's own SID in no entry | `build/journal/` protected (`D:PAI`): the user, `SYSTEM` and the Administrators, full control each, inherited by files and directories; the journal, `units/`, `store/`, `previous/` and their files inherit the three alone |
| a project under the profile | inherited from the profile: the user, `SYSTEM`, the Administrators | the same three, explicit and protected |
| the outside project the earlier start had made, opened by the fixed binary | — | the same: the journal rotated to `previous/1/`, an earlier start's stored file and unit manifest carry the three alone (the system carries a parent's new ACL down) |

The journal of a project elsewhere was not its user's alone, as WS-K35 and WS-RJ1 meant: the
sources of evaluations and their print strings were every local user's to read. Built (as the
review below left it):

- **`mt_platform::make_owner_only_dir`** (new module `owner_only.rs`): mode 0700 on POSIX, which
  fails for a directory another user owns; on Windows, at every start, a check and a repair: the
  directory a real one, no link or junction, before and again at the end; the user's SID from
  `whoami /user /fo csv /nh`; the directory's DACL read through `icacls /save` (SDDL, whatever the
  system's language — the machine's names are German) and, unless it is exactly the three
  entries a directory under the profile inherits (WS-MC4's reading of the token files' directory,
  the table's second row) — `(A;OICI;FA;;;<user>)`, `SY`'s and `BA`'s, protected —, the
  inherited entries dropped and the three granted (`/inheritance:r /grant:r`), every other SID's
  entry removed (`/remove`) and a deny entry of the three (`/remove:d`), each step only narrowing
  what others may do, then read again; the user made the owner of the directory and of all it holds
  (`/setowner /T`); every entry inside read (`/save /T`) and, where one holds an entry of its own
  or another SID's, everything inside reset to inherit alone (`/reset /T`) and read again. The
  programs run from `%SystemRoot%\System32` with `CREATE_NO_WINDOW` (a console program started by
  a process without a console would open a window) under a limit of 120 s, every path verbatim
  (`\\?\`, past 260 characters), links as links (`/L`); their messages are decoded from code
  page 850, the console code page of a German system. `Dacl` (SDDL's DACL: the directory's own
  form, the inherited form, the foreign SIDs), `owner_of_sddl`, `saved_entries` and
  `decode_console` are pure and tested on every system; `dacl_of` and `security_of` (`Get-Acl`,
  the owner too, which `/save` leaves out) read them back for the tests.
- **`Journal::open`** checks and repairs `build/journal/` so at every start on Windows, before it
  makes `units/`, `store/` and `previous/` inside it, which inherit it; a failure leaves the
  session without a journal (`open_for`, standard error), and a file system without ACLs keeps
  one with a note on standard error and in the start's record.

Departures and decisions, each with its reason:

1. *The brief's "the way WS-K35's arm sets ACLs inside the profile"*: no code sets an ACL there —
   the profile's inheritance does, as WS-MC4 read it. The slice gives the journal's directory that
   same ACL explicitly, so a project inside the profile and one elsewhere end alike.
2. *Processes, not a foreign function* (ADR-007's rule, as `descriptor_limit` runs `ulimit -n`):
   `SetNamedSecurityInfoW`, `GetVolumeInformationW` and the token's calls would be new foreign
   functions, the administrator's to approve; `icacls`, `whoami` and PowerShell are the system's
   own programs. ADR-007's note.
3. *At every start, the owners of everything inside set again*: the owner is no part of what
   `icacls /save` writes, and nothing else the system ships reads it without PowerShell, whose
   start alone costs more than setting it (readings below); a directory another account planted
   keeps its owner's right to change its ACL unless the owner changes, and so does everything it
   holds. The DACL of the directory itself is set only when it is not exact, since setting it
   walks the tree.
4. *Inside the profile too*, so that the rule does not depend on where the profile lies.
5. *A failure leaves the session without a journal*, said on standard error (`open_for`), as a
   POSIX `chmod` that fails does — except on a file system without ACLs (FAT, FAT32, exFAT, named
   by `System.IO.DriveInfo` through PowerShell only when setting the ACL failed or did not take),
   which keeps the journal as 0.6.0 did, every user's to read, and says so.

The owner of what the ssh session made was the Administrators group (an administrator's ssh
logon runs elevated, and such a token's default owner is the group), inside the profile and out;
the files a start makes after its check are so owned until the next start makes them the user's.

Tests: `owner_only`'s unit tests (the SID read from `whoami`'s line, `icacls`' arguments, the DACL
forms read on the machine — the drive root's, the directory's own, the inherited, with another
SID's entry, a deny, an entry of its own, rights short of full control, a null DACL, `LA` —, the
owner in SDDL, `/save`'s pairs, code page 850, mode 0700 on POSIX) and three on Windows:
`on_windows_a_directory_outside_the_profile_is_made_its_users_alone` (a scratch directory whose
parent lets `Users` read and `Everyone` modify, an entry of `Everyone`'s of its own, a directory and
a file inside made before, the file with an entry of `Users`' of its own: afterwards the directory
owned by the user, protected, exactly the three entries, everything inside owned by the user,
`SYSTEM` or the Administrators and inheriting the three alone, the same when made again; a
missing directory an error naming it),
`on_windows_a_junction_is_refused_and_a_long_path_is_made_its_users_alone` (a junction made by
`mklink /J` refused, its target's DACL unchanged; a path of 340 characters made so) and
`on_windows_a_directory_another_account_planted_is_taken_over` (a directory and one inside owned
by `LOCAL SERVICE`, letting `Everyone` do everything: afterwards the user's, exact; it needs a
token that may give a file another owner, `#[ignore]`d since the re-check, and ran with the ssh
logon's administrator token); `journal.rs`' `on_windows_the_journal_outside_the_profile_is_its_users_alone` (the same
parent; an earlier session's stored file with its own entry: after `Journal::open` and a snapshot
the directory exact and the user's, the journal, `units/` and its manifest, `store/` and the
earlier file, `previous/` inheriting the three alone; the next start making the user the owner of
what the last one made) and `on_windows_a_junction_where_the_journal_lives_is_refused` (its target
untouched and empty).

**WS-RJ3 on Windows** (its "For WS-MC4's Windows visit"). WS-MC4's visit ran its legs and its
probe there (above); WS-RJ3's review then changed the flood legs (M1: the test lets go of what the
server closed; m3) after that run, so the legs ran again here, on 95ff2b6a's debug build in a
clone beside the gate's, while the gate ran: `cargo test -p mt-net` 24, 12 and 8 passed;
`tests/serve.rs`' `silent_connections_to_the_served_port_leave_its_clients_served` and
`an_accept_that_finds_no_descriptor_keeps_the_server_serving` passed (23.0 s);
`tests/supervisor.rs`' `silent_connections_to_the_held_port_leave_its_clients_served`,
`silent_connections_to_the_private_port_neither_slow_nor_restart_the_server` and
`many_connections_at_once_are_all_served` passed (21.5 s). The probe (WS-MC4's Windows copy of
`flood_any.py`, 200 silent connections a second for 20 s, no limit, the same debug build): the held
port of `serve --project --mcp`, 1 318 silent connections opened, none refused, 7 of 7 genuine
requests answered, at most 1.15 s, the parent's handles flat at 157 and the child's at 88; an
unsupervised `serve --mcp --image`, 1 320, 7 of 7, at most 0.91 s, flat at 146 — as WS-MC4 read
them (1.04 and 0.85 s), on a machine the gate kept busy.

### After the review (2026-11-27 15:44)

The review of f9ce03e5 and f9f060b2: merge after should-fix 1.

- **Should-fix 1, the owner and the exact DACL.** `/inheritance:r /grant:r` kept other SIDs'
  explicit entries and never set the owner: on the drive root's ACL any user may rename `build/`
  and plant a `build\journal` of their own with `Everyone` full control, which the first version
  restricted and left them owning, their right to change its ACL intact. Now the DACL is set
  exactly and read back, the user owns the directory and all it holds, everything inside inherits
  alone, a link or a junction is refused before and after, and any failure refuses the journal
  (above). Not closed, and stated in `make_owner_only_dir`'s documentation: a process that opened
  the directory before the change keeps what it opened, and whoever may rename `build/` may put
  another directory in its place after a start's check — the journal's access is guaranteed, not
  the project folder's, which the CHANGELOG, `SECURITY.md` and the guide now say.
- **Should-fix 2, the tests**: they assert the owner, the protection and the three entries alone,
  and a junction (`mklink /J`, no elevation needed) and a planted directory of another owner are
  tested (above). Planting needs a token that may give a file another owner: the ssh session's,
  an administrator's elevated logon, could; elsewhere the test skips, saying so.
- **FAT and exFAT** keep the journal, every user's to read, with a note on standard error and in
  the start's record (`notes`); `image_info` does not show the record's notes, so it says nothing
  (a corpus change for a case nobody could test here). *Untested*: the machine has no FAT or exFAT
  volume with a letter (its one FAT32 partition has none), and making one needs elevation and a
  changed setting.
- **The messages** carry both outputs of the program, decoded from code page 850 (`icacls` wrote
  `Ungültiger Parameter` with 0x81 for `ü` to a pipe there); another OEM code page shows other
  letters.
- **Robustness**: every program under a limit of 120 s; the cost of a start's check, read on the
  administrator's Windows machine while the gate ran (data, not a measurement): over a journal of
  5 200 entries (5 000 stored files) `whoami` 12 ms, reading the directory's DACL 9 ms, the owners
  set 326 to 353 ms, every entry read 151 ms — about half a second —, and the first time the
  directory's DACL set 398 ms more; over 700 entries about 100 ms. The owners are set at every
  start (departure 3).
- **Long paths**: every path in its verbatim form, a path of 340 characters tested.
- **`mcp.rs`'s doc comment** of `create_private_file` no longer ties the token files to the
  journal.
- **f9f060b2's `as_chunks`** had run on Windows already (14:40, `mt-platform` 55, the journal's
  19, clippy there), after the first hand-back's text was written.

The fixes on Windows ran while the gate was in its phase B — the stage runs and step 1d's lanes,
the machine at 80 % —, at low load beside it (`cargo -j 2`, one test thread, about two of its
128 logical processors), judged unable to fail a limit of the gate's: its steps' limits are wall
times of hours and the soaks' budgets per test, against which two processors are within the
gate's own lanes' swing; the integration tests with `MANYTALK_GC_THREADS=2` as well. At the fix
(3822679e's code, debug, 15:46 to 16:05): `mt-platform` 61 passed, the three Windows tests among
them, the planted one run; `manytalk`'s unit tests 140 (the journal's 20), `tests/journal.rs` 12,
`tests/mcp.rs` 13, `tests/project.rs` 6, all passed; clippy there clean. On the Mac: `mt-platform`
44, `manytalk`'s unit tests 138, `tests/journal.rs` 12, `tests/mcp.rs` 18, `tests/project.rs` 6;
clippy and rustdoc for macOS and `x86_64-pc-windows-msvc`; `tools/docs_check.py`.

### After the re-check (2026-11-27 16:18)

The re-check of 3822679e and bc0dd83f: merge, should-fix 1 and 2 fixed; one more commit, this one:

1. *The owner step* ran `/setowner /T` with `/C`, and the owners were never read back: read on the
   machine, `icacls /setowner /T /C` answers 0 when an entry failed (`/T` without `/C` answered 3,
   stopping at it). `/C` is gone from `/setowner` and `/reset`: a failure refuses the journal,
   after one retry once everything inside was reset to inherit alone (an entry inside that denies
   the user `WRITE_OWNER` is so repaired, one that still refuses it refuses the journal). And
   since `icacls /T` walks into a junction even with `/L` (read the same way: a dangling junction
   inside failed `/setowner /T /L` at `dangling\*`), nothing inside may be a link or a junction —
   std's walk of the directory, before any recursive step; the system's own propagation of the
   directory's new ACL did not follow one (the test below).
2. *SDDL's short names*: `icacls` takes them after `*` (`*BU` granted and removed there), so
   `/remove` names a SID as `/save` wrote it and `full_sid` is gone; a SID no account maps to any
   more, which `/remove` refuses with 1332, is taken away by `/restore` of the three entries'
   SDDL, which sets the DACL whole and at once (read there: the orphan gone, the change carried
   down to the files inside).
3. *The elevated test* is `#[ignore]` with its reason, and fails when run without an elevated
   token: `cargo test -p mt-platform -- --include-ignored` on Windows runs it; slice WS-W2 ran it
   with the ssh logon's administrator token.
4. *The owners at every start* stay: running the recursive change only when the directory itself
   needed repair would leave the case of departure 3 — a planted directory with exactly the three
   entries and its planter as owner — owned by its planter inside.
5. *The code page* stays 850, a known limit of the messages alone: under another console code page
   their accented letters come out wrong; what is decided reads SDDL and exit statuses only.

6. *Found while running the tests from an ssh session* (whose shell is PowerShell 7): Windows
   PowerShell started from PowerShell 7 inherits its `PSModulePath` and cannot load its own
   modules — `Get-Acl` failed so, where the job started through WMI had passed. Every program now
   starts without `PSModulePath` (Windows PowerShell takes its default); `DriveInfo`, the shipped
   path's one use of PowerShell, is a .NET type and needs no module, but runs so too.

New tests on Windows: `on_windows_an_entry_of_a_sid_no_account_maps_to_is_taken_away` (an entry of
`S-1-5-21-1-2-3-1234` added through `Set-Acl`) and
`on_windows_a_junction_inside_is_refused_and_its_target_left_alone` (a junction made by `mklink /J`
inside: refused before any recursive step, the target file's owner and ACL as before). On Windows,
at the gate's low load as before (16:15 to 16:40): `mt-platform` 63 passed with
`--include-ignored`, the planted one among them, and 62 with one ignored without it, both from the
WMI job and from an ssh session; `manytalk`'s unit tests 140 (the journal's 20), `tests/journal.rs`
12, `tests/mcp.rs` 13, `tests/project.rs` 6; clippy there clean. On the Mac: `mt-platform` 44, the
journal's 19; clippy for macOS and `x86_64-pc-windows-msvc`.

### The NTFS tick (item 3; WS-MC4's m2; 2026-11-27 21:25)

On branch `ws-w2b` from batch O's `ws-bo` (668402d0: main e6e625be and WS-MV10), so that it writes
on WS-MV10's `sources.rs` and `journal.rs`. WS-MC4's settled rule trusted a stamp once its file
had been left alone `sources::SETTLED_AFTER` (2 s) *by now*: a same-size rewrite within one NTFS
tick of the image's own write — the base's stamp then the rewrite's on Windows, which gives a stamp
no identity — was missed for good once two seconds had passed without a poll or a compare.

- **Built**: every base (`sources::Base`) and every file the journal expects (`journal::Expected`)
  records `checked`, the moment before the metadata its stamp came from was read — at the grant's
  listing, a `now()` read, the checked write's stamp read through the temporary's handle right
  after the rename, the poll's renewal, a rebase; the snapshot's and the compare's listing, the
  journal's rebase and a write's end —, and `sources::settled_at(modified, checked)` replaces
  `settled(modified)`: an equal stamp stands for the bytes only when it was read two seconds or
  more after the file's last write, so that any later write, even of the same size, has a later
  time (FAT's two-second times included). A stamp read sooner is no proof: the file is read and
  hashed at every look, and a look that finds the same bytes renews the stamp and its time, after
  which it stands. Git's "racily clean" rule, the index's time the base's own read.
- **The cost** is WS-MC4's: a file the image wrote, or that changed, is read at each look within
  its first two seconds, and once more at the first look after them.
- **What stays**: a file rewritten with its time set back on purpose, the same size, after a base
  read late enough is not seen on Windows until its next change (WS-MV5's n2); a clock set back
  meanwhile can make a stamp look settled too soon, and so, as before, does a file system whose
  clock runs two seconds or more behind the process's (a network share), whose files' times then
  look older than they are.
- **After the review** (no blocker, three nits, fixed): a write's end counts its stamp as read at
  the write's start, since its bytes are not read again then (`PendingWrite::started`; a write
  reported two seconds late had its stamp trusted at once); `Sources::now` reads the stamp again
  after the bytes, and one that moved meanwhile renews nothing as settled; and the network share's
  clock above. Test: `a_write_that_ends_late_leaves_a_rewrite_within_its_tick_to_the_compare`
  (it fails with the end's time). Checks on the Mac (22:08): clippy for both targets, rustdoc;
  `manytalk`'s unit tests 148, `tests/journal.rs` 12. On the administrator's Windows machine
  (22:33, between WS-SC1's holds, a debug build at `-j 8`): the sources' and the journal's unit
  tests five times in a row, 33 of 33 each time, the three tick tests and the ACL's among them.
- **Tests** (both on every system, Windows' stamp made by setting the file's time back ten
  seconds and the base's read a millisecond after it): `sources.rs`'
  `a_same_size_rewrite_within_a_tick_of_the_bases_write_is_noticed_later_too` (the rewrite seen ten
  seconds on, a rebase reading it late enough after which the stamp stands without a read) and
  `journal.rs`' `a_same_size_rewrite_within_a_tick_of_the_snapshot_is_noticed_later_too` (the
  compare names it changed; the file put back, the compare renews the stamp, which then stands);
  both fail with the rule measured against now (`settled_at` patched to read the clock, run on
  the Mac and put back). `a_same_size_rewrite_at_once_is_noticed` reads `settled_at`'s edges.
- **Checks** on the Mac (21:52 to 21:58): clippy for macOS and `x86_64-pc-windows-msvc`, rustdoc
  for both; `manytalk`'s unit tests 147, `tests/journal.rs` 12, `tests/mcp.rs` 19,
  `tests/project.rs` 6 and `tests/serve.rs` 44, all passed; `tools/docs_check.py`. The Windows
  leg — the sources' and the journal's unit tests, five times — waits for a gap between WS-SC1's
  holds.

## Implementation notes of slice WS-MV10 (2026-11-27)

K.7's take-over under K6 (b) (the administrator's decision D140, as recommended): a read-only
process takes writing over when the writer ends, after offering what the writer wrote through
K.8's approval, and opens the project's journal as it does so. Begun 2026-11-27 11:50 on main
95ff2b6a; the design 12:05, these notes 12:20. C.3 and K.7 are amended above as built, and WS-MV5's
departure 9 is marked.

**What was built.**

- **Noticing the end** (`crates/manytalk/src/takeover.rs`, new). The writer's end is its lock
  coming free: the operating system releases it with the process, killed or not, so a writer that
  stops and one that crashes look the same. The process that holds the floor tries the lock every
  two seconds, K.8's poll period (`FloorWatch::poll`, `POLL`), in the loop it runs anyway: the
  supervisor's parent under `manytalk mcp` and `serve --project --mcp` (its 100 ms loop; it holds
  the marker across restarts, WS-RJ2) and a browser-only `serve --project` in its serving loop.
  The try is `ProjectLock::take_or_mark`, WS-MV5's, unchanged: `flock` on POSIX, `LockFileEx` on
  `mcp.held` on Windows (WS-K35's arm). No new loop, no file watcher.
- **The take-over, all or nothing.** When the try succeeds the process holds the lock; then, in
  order: it says what it is in `mcp.writer` (the words a writer's start writes), removes the
  temporaries an interrupted write left and the images of read-only processes that are gone
  (`FloorWatch::took`), and its body — under a supervisor told by a control line, `{"floor":
  {"writes": true}}`, read as fail-safe as the start line (`supervisor::read_only_word`), the start
  line of every later child saying `"writes": true` — opens the project's change journal
  (`journal::open_taking_over`) and grants it to every worker's host, and only then opens the
  host's floor (`takeover::apply`, `Sources::take_over`). The poll's answer says `takingOver` while
  the image has not read the journal's start record (`journalRecovery`, which clears it), and the
  floor keeps naming the writer before meanwhile, so that the host and the image's sources writer
  both refuse every write (as fixed after the review; at first only the image refused); the
  MCP endpoint, which looks at the host's floor before every call and every two seconds in its
  slices (`checkFloor`, `checkFloorIfDue`), starts the journal (`startJournal`: the recorder, the
  start unit closed over the files as they are, the writers of the session before restored), has
  the writer read its floor again (`refloor`), and from then on the code-changing tools and the
  tabs write. A browser-only server keeps no journal, as at its start: its floor opens at once.
- **The race.** Of two read-only processes trying at once the system's lock lets exactly one win;
  the other's try fails, and the words it names the writer by — read from `mcp.lock` and
  `mcp.writer`, as at a start — changed: its floor names the new writer (`FloorChange::Writer`,
  `Sources::set_writer`; under a supervisor the control line `{"floor": {"writes": false,
  "readOnly": …}}` and the start line), and its endpoint's next reply says so once. A start after
  the take-over reads only, naming the new writer, as any second start does.
- **What the writer wrote.** The take-over writes no file. What the writer changed since this
  process read it differs from its base and has been listed all along (`diverged`, K.8); every
  write of such a file is refused by the compare before effect, as before, until the file is taken
  in — `adopt_changes`, after the user's approval, or **Load from disk…** — or the process
  restarts from the files. The take-over's notice names those files, `adopt_changes` and the
  restart.
- **What everyone is told.** The first reply after the take-over carries `floor` — `writes`, the
  writer `before`, whether the journal is `recording`, the `writer` name the endpoint's changes are
  written as (D146; null for a writer per Claude Code session, D144) and the `diverged` paths —
  and its sentence ("This process writes the project now: … ended …"), once, as the recovery's
  report is carried once (`reportFloorInto:text:`). `image_info` reads the floor live: `readOnly`
  null, `tookOverFrom` the writer before, `writeGrantHolder` this endpoint and the tabs. Each
  connected tab's session reads the writer's floor after its pump's poll and pushes `session.floor {
  readOnly, before }` when it changed (`ToolSession >> pushFloorIfChanged`); the page's banner then
  says that this server writes, naming the writer before, for a minute, and the bar of Load from
  disk… is read again.

**Readings of K.7 and departures, each with its reason.**

1. *The process that holds the floor notices, not the image's poll.* K.7 asks for the end "within a
   poll period of the existing poll": the try runs at that period in the loops that exist — the
   supervisor's parent holds the marker, so its child cannot take it (a child's lock would go with
   a restart, and another process could take writing over meanwhile, WS-RJ2's reason) —, and the
   image learns of it at its own poll and its endpoint's look before every call.
2. *A killed writer's journal is set aside, not recovered* (as corrected after the review).
   WS-RJ1's start continues a session that ended without its `stop` and recovers it: it restores
   the files the writer wrote after its last closed unit, installs again the methods its
   evaluations installed up to that unit, offers the entries after it for replay, and rebuilds
   the image. A take-over has a running image that was never that session's, and the restoration
   would write files over the writer's changes the process has not taken in — what the brief
   forbids. So the take-over opens the journal as a start does but with
   `journal::Start::TakeOver` — and a browser-only server, which keeps no journal, sets the
   session aside alone (`Journal::set_aside`) —: such a session is kept as the previous one,
   `build/journal/previous/1` (later starts shift it on), and is not recovered, there or by any
   later start. That **drops** what WS-RJ1's start would have given back: the methods the killed
   writer installed by evaluation and never wrote are not installed again, and its entries after
   the last unit are not offered (what it wrote is in the files, which the take-over offers, K.8).
   The take-over's MCP notice and the page's banner say so and name the directory, whose
   `journal.jsonl` is one JSON line an entry, for the user to read. A new session begins, carrying
   the writers of the session before (WS-MV7's first line); a later restart of the new writer's
   image continues *its* session as WS-RJ1 says.
3. *The start unit closes over the files as they are.* WS-RJ1 closes no unit over files the image
   does not hold (its departure 10); the take-over's start unit is the files as the writer left
   them, the state a fresh start would build from, while K.8's bases still guard every file the
   image does not hold. A rewind to that unit rebuilds the image from the writer's files.
4. *The notice is carried once, by the next reply*, as the recovery's report is: it is a state
   change of the process, not a change of a target any workspace registered (K.2), and the gate
   (K.4 item 2) does not hold for it — every write that could go wrong is held by the compare.
   `image_info` says the role at any time.
5. *The writer's own words* (D144, D146) are the writer the endpoint's changes are written as —
   `Claude Code <name>`, or each Claude Code session's own —; the process says what it is in
   `mcp.writer`, for the others.
6. *The supervisor's parent holds the lock it took over* in its own state and releases it when it
   ends (`impl Drop for Parent`), after its child ended, as the front releases the lock it took at
   the start; a browser-only server puts it in the cell its stop releases.
7. *The writer's floor is read whenever it is asked* (`SourcesWriter >> readOnly` reads the host
   each time, a call that lists no file), so that a browser-only server whose tabs are not
   connected sees the take-over at its next check, not only at a poll.
8. *`adopt_changes` and Load from disk… are called as they are*: WS-K45 extended that path to a
   changed `package.st` (merged into this branch at 03123ba3, not yet reviewed), so a take-over
   offers the writer's package records through it too, as its test shows.

**Tests.** Rust: `sources.rs`'
`the_floor_opens_at_a_take_over_and_the_compare_still_guards_the_writers_files` (a new writer named,
the floor opened under `takingOver`, the journal started, a file the writer changed refused
`conflict` and left, another written); `journal.rs`'
`a_take_over_ends_a_killed_writers_session_and_restores_no_file` (a session with a closed unit and
no `stop` kept as `previous/1`, a new session, no file restored); `takeover.rs`' two (the watch's
period, the marker taken once the writer released it, of two readers one winning and the other
naming it; the word applied once, the journal before the floor); `supervisor.rs`'
`a_floor_line_reaches_the_body_read_as_the_start_line_is`. `tests/mcp.rs`:
`a_reader_takes_writing_over_when_the_writer_is_killed_and_a_third_start_reads` — WS-MV5's
two-process leg, whose third start would now race the take-over, reworked: the writer saves a method
and redefines its package, the reader sees both as `diverged`; the writer killed by `SIGKILL`
(`TerminateProcess` on Windows), the reader's `image_info` answers `readOnly` null and
`tookOverFrom`, its first reply after the take-over names both files and `adopt_changes`, its save
over the class's file is refused and the file left, the `package.st` taken in on the user's yes
through `adopt_changes` (WS-K45), another save written and journaled, the killed writer's session in
`previous/1`, not recovered; a third start reads only, naming the reader; the reader's own image
gone with its stop — and `two_readers_race_when_the_writer_stops_and_one_takes_writing_over` (the
writer's clean stop, exactly one reader writing, the other naming it in `image_info` and in a save's
refusal, the new journal after the writer's session that ended with its `stop`). `tests/serve.rs`:
`a_browser_only_reader_takes_writing_over_when_the_writer_is_killed` (a tab of a browser-only `serve
--project` pushed `session.floor` with no writer and the writer before, its save written,
`mcp.writer` the server's, a later `manytalk mcp` reading only and naming it). Corpus:
`SourcesWriterTest >> testTheFloorFollowsTheHostAndWaitsForATakeOversJournal`, `ToolSessionTest >>
testATabLearnsOfATakeOverAndItsSavesAreWrittenThen`, `McpEndpointTest >>
testAReadOnlyEndpointTakesWritingOverWhenTheWriterEnds` (a save refused `readOnly`, still refused
under `takingOver`, the note once after the journal records, `image_info`'s new role, the writer's
file refused `conflict`, the save written once the file is the image's again).

**Checks** (the Mac, 2026-11-27 14:3x, on the branch with WS-K45 merged; targeted, no timed runs,
every build and test started by a script that waits while `MEASURING` or `QUIET-WANTED` exists —
before it, from 13:16:28 to 13:17, a compile, the unit tests, two legs and two image builds of this
slice ran inside WS-SC1's timed hold H3, whose start fell between a check and the build):
`cargo test -p manytalk` — the unit tests 143, `tests/mcp.rs` 19, `tests/serve.rs` 43,
`tests/supervisor.rs` 20, `tests/journal.rs` 12, `tests/project.rs` 6, `tests/cli.rs` 4 —;
`Mcp-Server`, `Web-Tools`, `Web-Server` and `ClassDefinitionReaderTest` under the reference and
the parallel executor on the release binary over a fresh image (415 passed each); `manytalk lint
corpus`; clippy (`-D warnings`, all targets) and rustdoc (`-D warnings`) of `manytalk` for macOS
and `x86_64-pc-windows-msvc`; rustfmt; `tools/docs_check.py`, `tools/cli_doc_check.py`,
`tools/plugin_check.py` (all ten checks), `web/embed.py --check`; the browser legs default and
`--disk` (the page loads with the new banner's code, no console problem).

**The administrator's Windows machine** (2026-11-27 14:36 to 14:38, the branch at d838243a, whose
later commits change comments alone; a debug build in a work directory of the slice's own, data,
no timed run): `cargo test -p manytalk --bins` 143 passed — the lock's two Windows tests and
`takeover.rs`' race over `LockFileEx` on `mcp.held` among them —; `--test mcp` 14 passed (its
POSIX-only legs are not built there), the killed-writer leg with the writer ended by
`TerminateProcess` and the race leg among them; `--test serve` 38 passed, the browser-only reader's
leg among them. WS-K35's arm needed no change: a read-only process's try opens `mcp.held` and fails
its lock while the writer lives, and takes it once the writer is gone, the release's lag after a
kill covered by the next try.

### After the review (2026-11-27 16:4x)

The independent review found the slice mergeable after its should-fixes — it confirmed the order
of the take-over, the race (one lock a handle, never inherited), the compare and the tests — and
WS-K45 was merged again at e799741c, after its own review. What changed:

- **1, the writer after a take-over.** The workspaces a Claude Code session opened while the
  process served the project read-only told no journal recorder their client — there was none —,
  and `startJournal` did not tell the new one, so the take-over's lines named no `client`: after a
  restart `restoreWriters:` took their code for each workspace's own, and the same session (D144),
  or every session under the writer name (D146), was asked before replacing its own code. The
  recorder is now told every known workspace's client as the journal starts. The race leg checks
  that a change through a workspace opened before the take-over names its session, and that after
  a restart the same session's new workspace replaces it unasked while a workspace of no session is
  asked; without the fix the leg fails at the line's `client`.
- **2, a browser-only take-over left the killed writer's journal.** A later `manytalk mcp` start
  then recovered that session and restored, over what the user had taken in and built on, the
  files the writer wrote in its open unit. The browser-only path now sets that session aside
  (`Journal::set_aside`), as `journal::Start::TakeOver` does for the MCP path; `tests/serve.rs`'
  browser-only leg has the writer write a method in its open unit, and a start after the server is
  gone recovers nothing, the method still in the files. SECURITY.md says both paths set it aside.
- **3, departure 2 corrected.** WS-RJ1's start would also install again the methods the killed
  writer installed by evaluation and offer its later entries; the take-over drops both. Departure
  2 says so, and the MCP notice (`floor`'s `setAside` and its sentence) and the page's banner
  (`session.floor`'s `setAside`) name `build/journal/previous/1` and how to read it.
- **4, the supervised `serve --project --mcp` reader** has a leg of its own in `tests/serve.rs`:
  the parent takes the marker, its child opens the journal before its floor, and over the held
  port `image_info` answers the new role, a save is written and journaled, the parent holds the
  lock.
- **Nits.** The host now refuses every write while a take-over's journal waits for the image: the
  floor keeps naming the writer before until the image read the journal's start record (so no
  placeholder words exist in the image any more, which had leaked into refusals and
  `tookOverFrom`). A writer that describes itself anew — `serve --mcp` names its port once it
  serves — is no new writer: the holder (`process <pid>`) is compared (`takeover::holder_of`,
  `SourcesWriter class >> holderOf:`), the words still updated. `Server`'s doc comment is back on
  `Server`; the writer test's write over the writer's file is refused and the file left;
  `corpus/Web-Server/PRIMITIVES.md` names `takingOver`, `setAside` and `journalRecovery`'s side
  effect; `McpEndpoint`'s class comment names the take-over; the slice's new lines are within 100
  bytes (tables and string literals aside). The killed-writer leg: about 20 s of it is one
  `list_packages` in a debug build (every package's base), older than the slice; it is asked
  while the reader starts now, and the leg takes about 44 s where it took 61 s — the take-over's
  own poll costs two seconds at most, so no shorter period was added for the tests.

The batch branch's fix e6e625be (WS-K45's `retryPackagesIn:refused:`, its loop temporary marked
`var`, which mt-boot's `tests/temporaries.rs` checks) is made here too.

Checks after the review (the Mac, 2026-11-27 16:41 to 18:16, every step started by a script that
tests both locks right before it — two of this round's commands had started before a hold began
and ran on into it, one stopped after a minute —; no timed run): `cargo test -p manytalk` — the
unit tests 144, `tests/mcp.rs` 19, `tests/serve.rs` 44, `tests/supervisor.rs` 20,
`tests/journal.rs` 12, `tests/project.rs` 6, `tests/cli.rs` 4 —; `cargo test -p mt-boot --test
temporaries`; `Mcp-Server`, `Web-Tools`, `Web-Server` and `ClassDefinitionReaderTest` under the
reference and the parallel executor on the release binary over a fresh image (418 passed each);
`manytalk lint corpus`; clippy (`-D warnings`, all targets) and rustdoc (`-D warnings`) of
`manytalk` for macOS and `x86_64-pc-windows-msvc`; rustfmt; `tools/docs_check.py`,
`tools/cli_doc_check.py`, `tools/plugin_check.py` (all ten), `web/embed.py --check`; the browser
legs default and `--disk`.

The administrator's Windows machine again (2026-11-27 17:25 to 17:28, the branch at 1a7d1c2f, two
build jobs and one test thread beside another slice's gate; data): `cargo test -p manytalk --bins`
144 passed, the take-over's, the set-aside's and the lock's unit tests among them; the take-over
legs of `tests/mcp.rs` (the killed writer, the race with the restart's attribution) and the lock
legs, 4 passed; `tests/serve.rs`' browser-only and supervised readers' legs and the lock's leg, 3
passed. The work directory was removed afterwards.

## Implementation notes of slice WS-K45b (2026-11-27)

The re-check of WS-K45's fix round asked for three follow-ups; none needed a decision of the
administrator. Begun 18:15 on main e6e625be (batch N, which also marked `retryPackagesIn:refused:`'s
loop temporary `var`, as mt-boot's `tests/temporaries.rs` asks; that test is among the slice's
checks since); these notes 18:26.

1. **Browser legs for the review's points 3 to 5** (`tools/browser_check.py`, `--edit`'s step 1c,
   `edit_package_followups`): a clean pane read again when the second tab changes the comment; text
   typed with its input event, the package left for Kernel-Objects and Edit package… again bringing
   it back; and three rounds on a package of their own (`edit_removed_package_name`) that the second
   tab defines and, under the first tab's typed text, removes — the pane keeping the text, the
   compare view showing theirs absent, then Keep mine defining the package again with the text, Take
   theirs closing the pane with the package gone, Merge making the pane New package…'s with the
   text and Define defining it. The mirror test checks that the leg's verdict includes the step and
   that the leg removes its packages again.
2. **A `returned` mark.** A file back at its base reached Claude as "changed on disk" with a source
   the image's, and a method added on disk and removed again as "removed on disk". A record of such
   a return now says so: `SystemChange` has a field `returned` (`onDisk:…returned:`, `isReturned`;
   a field at the end, every copy of a record keeping it), which the sources writer's
   `forgetReturned:` sets (`changeOfTarget:in:returned:`). The endpoint's notice of it carries
   `returned: true` and `onDisk: true`, no source, and reads "… returned on disk by a file on disk
   at … — back to what the image last read or wrote there: the change on disk is gone, nothing to
   take in, and its writes go through again" (`addNewVersionOf:to:`, `textOfNotice:`).
   `adopt_changes`' listing: a file `code.loadFromDisk` found differing no more (`inSync`) carries
   `returned: true` and reads "returned: back to what the image last read or wrote there, nothing to
   take in" (`markReturnedIn:`, `textOfAdopting:`); its reply when nothing differs says what the
   mark means. *Reading:* a returned file is not in the dialog's listing, which lists what differs;
   the notice that heads the call's reply is where the model meets it — the gate holds a write
   until it is delivered, `adopt_changes` included. The tool's description says it too (`McpTools`;
   the plugin's generated files written by `plugin_check --write`), as do the guide and the
   workflow skill.
3. **An unread file back at its base: announced.** The decision: yes. A workspace or a page told
   that a file changed on disk — even one the poll could not read — should hear that the change
   went, or its bar and its notices keep naming a file that is the image's again; the record says nothing
   of the file's content (no version), only that it returned. On the way: a class or extension file
   that does not read as Tonel was cut into a target of its own with no hash (`unreadTargetOf:hash:`
   from `classTargetsOf:…`), whose version — the hash — was nil like no announcement's, so that it
   was listed but never announced; `take:epoch:` now gives such a target the file's hash, so that it
   is announced once per version, and its return too.

**Tests.** `SourcesWriterTest >> testAFileBackAtItsBaseIsAnnouncedAsGone` (the return record marked
returned) and `testAnUnreadFileBackAtItsBaseIsAnnouncedReturned` (a class file whose keyword is
followed by no dictionary announced as a change on disk, not returned, then back at its base
announced returned with no version); `McpEndpointTest >>
testAFileBackAtItsBaseIsANoticeMarkedReturned` (the notice's mark, text and missing source;
`adopt_changes` held for the returned notice, then saying nothing differs and what the mark means);
`tools/tests/test_browser_check.py >> test_the_edit_leg_requires_edit_packages_follow_ups`, and the
`--edit` leg's step 1c.

Checks (the Mac, 2026-11-27 18:30; targeted, no timed runs, each started only while no `MEASURING` or
`QUIET-WANTED` was held): `Web-Tools`, `Web-Server`, `Mcp-Server` and `Kernel-Tests`'
`SystemChangeNotifierTest` and `CodeRegistryTest` under the reference and the parallel executor
(448 each, 0 failed); `cargo test -p mt-boot --test temporaries`; `manytalk lint corpus`;
`web/embed.py --check`; `tools/tests/test_browser_check.py` (106); the browser legs `--edit` and
`--disk` on throw-away servers, each stopped by its stop line; `tools/plugin_check.py` (10 of 10,
its generated files written); `tools/docs_check.py`.

### After the review (2026-11-27 19:52)

The review found the record's shape sound — an old record reads as not returned, the plain copy
keeps the mark one of its words, and a record of a file on disk never enters the journal — and asked
for one fix and four nits; all are made.

1. *A file that does not read as Tonel got the wrong words* (older than the slice, but the slice
   made such records far more frequent): the notice said "changed on disk … adopt_changes takes it
   in … removed on disk, or too long", the approval dialog "removed from the image, as on disk",
   and the page "— removed on disk", while the load refuses such a target. The record now carries
   a mark of its own: `SystemChange`'s field is `mark`, `#returned` or `#unread` (`diskMarks`,
   `onDisk:…mark:`, `isReturned`, `isUnread`), the sources writer marking the record of a file
   the poll could not read `#unread`. The notice carries `unread: true` and reads "… changed on
   disk … — the file does not read as Tonel (or is too large for a poll): fix the file, or restart
   from the files; nothing of it is taken in …"; `adopt_changes` never asks the user for such a
   file — it is left out of the dialog and of the load, and named apart (`unread` in the reply,
   `textOfUnread:`), the call answering at once when nothing else differs; the page's Load from
   disk… says the same and does not load it. `McpEndpointTest >>
   testAFileThatDoesNotReadAsTonelIsNoticedSoAndNeverOffered`.
2. *`inSync` named two cases* (nit): `code.loadFromDisk` now answers `returned` for a file back
   at its base on its own since it differed (`SourcesWriter >> returnedOf:`, the paths
   `forgetReturned:` forgot until they differ again) and `inSync` for one that never differed or
   whose differences the image caught up with; `adopt_changes` marks only `returned`.
   `ToolSessionTest >> testALoadNamesAFileBackAtItsBaseReturned`.
3. *The workflow skill* (nit) now uses the notice's own words, "what the image last read or wrote
   there" — a change an evaluation made and no tool wrote still differs from the file —, and names
   the `unread` mark.
4. *The Changes view* (nit) shows the mark: a record's kind reads "…OnDisk, returned on disk" or
   "…OnDisk, does not read as Tonel" (`kindLabel` in `web/mt-changes.js`; the stream's records
   carry `returned` or `unread` when they have one, `ToolSession >> describeStreamChange:`). It
   is shown, not left out: a page that heard of the change on disk should see that it went.
5. *The 1c mirror test* (nit) is left as it is: the leg itself asserts each step.

Checks of the fixes (2026-11-27 19:52; each started only while no `MEASURING` or
`QUIET-WANTED` was held):
`Web-Tools`, `Web-Server`, `Mcp-Server` and the notifier's and registry's tests under both
executors (450 each, 0 failed); `cargo test -p mt-boot --test temporaries`; the browser legs
`--edit` and `--disk`; `web/embed.py --check`; `tools/plugin_check.py` (its generated files
written); `tools/docs_check.py`.

## WS-K51's note (2026-11-28)

The Windows release gate on the 0.7.0 candidate (main e2f8c3a1) failed once at step 1d
(`gc-verify-compact`: the verifying binary, `MANYTALK_GC_STRESS=10000`, 63 workers, `--gc-compact
always`, the region formed): `McpEndpointTest >> testABrowserTabsCancelReachesTheWorkspacesSession`,
"schedule #mcpTabCancelHeld incomplete: #(#mcpTabCancelHeld)" — the test's evaluation never
arrived at its checkpoint. The verifiers found nothing, and the step, the test alone over 20 seeds
under the verifier and over 100 on the release binary passed again. ADR-033's notes of WS-FC2 had
met the same failure once (63 workers, `--gc-compact always`, the region at `off`).

**The race is the test's.** `runSchedule:during:` fails unless every checkpoint of its script was
arrived at (ADR-011 A.1). The evaluator records its turn's pid in the control cell
(`ToolEvaluator >> recordingTurn:`) before `ToolSession >> evaluate:id:` checks the arguments,
parses the source for its warnings, compiles and runs it; the test cancelled as soon as
`evaluationPid` answered the pid. A cancel that reached the session in between cancelled the
evaluation before `Checkpoint reach: #mcpTabCancelHeld`, and the script reported the checkpoint
never arrived at. The product did what it should: the cancel was taken, the reply was
`evaluationCancelled` and the workspace went on (the test got past both waits that follow).
`ToolSessionTest`'s cancel tests had the same window closed already: they cancel once the
evaluator waits on `#checkpoint`.

**The fix** (`McpEndpointTest >> serveUntilHeldAt:`): the endpoint is served, with `serveUntil:`'s
bound, until the installed script's remaining no longer names the checkpoint — a process arrived
there and is held, the script ordering the release before it —, and only then is the cancel sent.
The test still proves what it proved: a tab's cancel of a held evaluation reaches the workspace's
session, the reply is `evaluationCancelled`, the workspace goes on. The two other tests that cancel
a held evaluation once its pid was recorded had the same window and wait the same way:
`testTheClientsCancelEndsTheEvaluationAndNothingIsSent` and
`testLegacySessionsKeepTheirRequestIdsApart`. The tests that release a held evaluation instead of
cancelling it have no such window (the evaluation arrives at its checkpoint later, and still
counts), and those whose cancel is the endpoint's own timeout
(`testATimeoutCancelsTheEvaluationAndProgressIsReported`,
`testAnInspectionThatNeverAnswersIsCancelledAtItsLimit`) count their limit from the request's
send, 140 ms and 1.2 s at their 20 ms a second, a wider margin than a poll: left as they are.

**Before and after** (the Mac, 2026-11-28; no timed run, each started only while no `MEASURING` or
`QUIET-WANTED` was held):

- *Before, as the test was.* Not met on the Mac: the gate's leg (the image suite under the
  verifying binary, `MANYTALK_GC_STRESS=10000`, `MANYTALK_GC_EAGER=1`, 63 workers, 15 copy
  threads — the Mac's cores less one —, `--gc-compact always`, `--gc-frozen-code on`) three times,
  2 003 passed and 0 failed each; the test alone under the same settings over seeds 1..1000, and
  over 200 seeds on the release binary under `--parallel`, passed. The window is narrow: a cancel
  goes from the test's process through the session's front process to the evaluator's turn, and
  the evaluator only has to parse and compile one line meanwhile.
- *Before, the window widened.* A scratch copy of the test (never committed) with a loop of 300 000
  additions before the checkpoint failed every seed, 20 of 20 run one by one on the release binary
  under `--parallel`, with the gate's text, "schedule #mcpTabCancelHeld incomplete:
  #(#mcpTabCancelHeld)"; its twin without the completeness assertion showed over 100 seeds what
  such a cancel does: the reply `evaluationCancelled`, the script's remaining
  `#(#mcpTabCancelHeld)`, the workspace's next evaluation 7. The same widened test with
  `serveUntilHeldAt:` passed 100 of 100 seeds.
- *After.* The three tests over seeds 1..1000 at 63 workers under the verifying binary (the gate's
  settings above) and on the release binary under `--parallel`, and over seeds 1..100 under the
  reference executor: all passed. `Mcp-Server` under both executors, 129 of 129 each; the gate's
  leg on the fixed tree once, 2 003 passed and 0 failed.

Checks (the Mac, 2026-11-28, 11:47 to 12:08): `Mcp-Server` under both executors; the three tests
over the seeds above; `cargo test -p mt-boot --test temporaries`; `manytalk lint corpus`;
`tools/docs_check.py`.

## Implementation notes of slice WS-MCH (ADR-035 I; D136, D153, D155 to D158; 2026-11-28 and 29)

MCP's own release, ManyTalk 0.7.0, a minor version (I: "The release is a minor version of its
own"; the administrator's decision D136, question 4, and D148's next release), with the method
cache of two ways the administrator put into it (D153, D159) and the third-party notice (D154). Its
gates as D155 to D158 say: one consolidated Claude Code session of the administrator's before the
acceptance (D155), the §34.4 baseline on a quiet night (D156, slice WS-P13), this record and
ADR-033 marked Accepted as built at the acceptance (D157), the Windows machine quiet and the
project's (D158).

**The cut** (branch `ws-mch` from main b0c525d9, the code final for 0.7.0; 2026-11-28 02:05 to
02:25; pushed with the review's 5cdf4452 as main 5cdf4452 once `scripts/check.sh` passed on it,
02:33 to 03:09):

- *The version 0.7.0* wherever 0.6.0's cut set it (1a5f7ef6): the workspace version and the lock
  file's 18 members; `StagedConformance`'s record and its tests, the statement of ManyTalk 0.7
  (`docs/maintain/conformance.md`, `tools/spec_matrix.py`'s heading, the README's and getting-started's
  anchors); the tests that pin the version line and the archive names; the release gate's step 8,
  its messages citing I, and its test; `docs/use/cli.md`'s help line; the plugin's manifests and the
  evals' mocks. Step 8's rows in `docs/maintain/development.md` and `docs/maintain/conformance.md` followed
  (8abf2ce7). The image format, the bytecode and the runtime layout stay 0.6.0's (1, 2 and 10).
- *`CHANGELOG.md`'s `[0.7.0]`* (ffc3cdf3), in `[0.6.0]`'s structure under an empty `[Unreleased]`,
  its date the placeholder until the tag: the MCP commands no longer a preview and what is new
  since 0.6.0 (the take-over, Edit package… and `package.st` from disk, the `returned` and
  `unread` marks, `approvalTimedOut`, the journal's ACL wherever the project lies, the NTFS tick,
  the retired versions apart, the package records from the manager alone), the method cache with
  its prices on both machines, the notice, the fixes; `[0.6.0]`'s known limits re-read against the
  code — the take-over, the package record from disk, the journal's ACL, the NTFS tick and the
  `Plain` loop's cost dropped as closed, the rest kept —, and the new ones the slices state
  (D159's cost at `off` on x86-64, WS-SC1's open items, WS-W2's ACL gaps, the code page, the
  stamp's residue, WS-K45's packages added or removed on disk, WS-MV10's set-aside session).
- *The documents* (5147ff32): README (the Claude Code row released in 0.7.0, the paragraph under
  the table, What is different, the quickstart, the archives), SECURITY (0.7.x alone, D45),
  CONTRIBUTING (the ninth release; ADR-033 and ADR-035 at 0.7.0's acceptance, D157), the roadmap
  (0.7.0 current, the ADR-035 row released, two smaller items, two Done rows), the guide,
  getting-started and architecture without "preview", and ADR-033 H.7's note.

**The release gate on 5cdf4452 on the administrator's Windows machine**
(`scripts/release-gate.sh --seeds 1000` without `--with-benches`, step 5 being data there; a fresh
work directory, the candidate from a full bundle sent by scp, never the share's mount, the gate
started detached through WMI under a limit of six hours and waited on by its pid; 2026-11-28
03:11:29 to 06:39:17, 3 h 28 min, exit 1, at 63 workers and 47 test threads, rustc 1.99.1
(58cf8f9c3 2026-10-13); the machine quiet and ours (D158), but the gate's phases ran side by
side, so its times are data, not measurements):

- *Passed*: every step but two — step 0, the stage-6 and stage-7 gates, all 47 of step 1d's parts,
  2, 3, 4, 6, 7, 8 and 9.
- *Failed*: step 1c, every run of Example 20 under `--level0=broad` but the parallel executor's GC
  stress:
  `Example20Level0SuffixRecovery>>testTheSuffixIsRecoveredAfterThePublishedBalance`, "schedule
  #depositAfterPublishedBalance incomplete: #(#level0Recovered)" (the reference run at seed 1,
  the interleavings, GC stress, one worker, the soak at seed 30, the trace), so E-33.6-20 failing,
  299 of 300 rows, five disagreements. It failed on the release machine too; bisected there, one
  test over 30 seeds: passing at 95ff2b6a (WS-W2's passing gate), 24f95e8b (WS-SC1 alone),
  1bf6c263 and ac206ebe, failing from 63169227 (WS-K46's merge) on, e6c37ffa, b0c525d9 and the
  candidate among them. The cause (slice WS-K50), the test's harness, not the product: its
  recompile of the two computations ran the in-image compiler under the flag right before the
  program, whose predictor records filled `interestOn:`'s set of two ways at some layouts of the
  image — WS-K46's counting fixtures moved it into one —, so that it ran inline and nothing was
  recovered; the harness now resets the predictor, `check.sh` runs Example 20 under the flag, and
  the predictor's sets are a known limit. And step 5, `baseline_check`'s "re-measure"
  (no 0.7.0 baseline yet; known).
- *Its archive*: `manytalk-0.7.0-windows-x86_64.zip`, 14 116 498 bytes, SHA-256
  `f379fe90ef5dd3b9dbc64e9812f94f2541bf79d466520d05b42abeb6f3595572`, superseded.

**The gate again on e2f8c3a1** (5cdf4452 with WS-K50; 07:56:01 to 11:22:32, exit 1). The whole
gate, not steps 1c, 7 and 9 alone: the corpus change rebuilds the image every step reads — the
failure it fixed followed the image's layout —, and step 1c's judge reads steps 1 and 1b's
results, which a fresh work directory lacks, so that the whole gate cost about the wall time of
those three. Step 1c passed in every mode. Step 1d's `gc-verify-compact` (the verifying binary,
`MANYTALK_GC_STRESS=10000`, 63 workers, `--gc-compact always`, the region formed) failed once:
`McpEndpointTest>>testABrowserTabsCancelReachesTheWorkspacesSession`, "schedule #mcpTabCancelHeld
incomplete", the verifiers finding nothing; run again at once the step passed whole, and the test
alone passed 20 seeds under the verifier and 100 on the release binary. The cause (slice WS-K51): a
race in the test, whose cancel could arrive before the evaluation was held at its checkpoint; three
MCP cancel tests now wait for the hold. Step 5 as before. Its archive: 14 117 420 bytes, SHA-256
`5c0ae6e6625e816d848b53020992b073fed7b88fbf9c3586ce371a717410d2fb`, superseded.

**The gate on 88b60ca9** (e2f8c3a1 with WS-K51; the whole gate again, for the same reasons;
12:47:12 to 16:12:49, 3 h 26 min, exit 1):

- *Passed*: step 0 (five builds, 43 s each side by side; the image); the stage-6 gate (runs 8 943
  s; the soak's 1 055 tests over 1000 parallel seeds at 63 workers, 925 passed and 130 skipped; all
  240 rows of stages 1 to 5 and all 290 of stages 1 to 6), the stage-7 gate (9 104 s; the
  differential check of 3 792 test outcomes, 65 traces and 400 workload runs, none disagreeing with
  the oracle; all 292 rows of stages 1 to 7) and the stage-8 gate (9 569 s; 3 784 test outcomes,
  the trace check over 381 690 events; all 300 rows of stages 1 to 8), side by side; all 47 of step
  1d's parts at 1, 4, 8, 63 and 127 copy threads (the heap's tests 276 passed; the
  oversubscription soak 1 756 s); the fixpoint (9 208 methods, 10 517 blocks, 0 differences); the
  statement in six legs and the matrix; the browser checks, 16 of 16 legs; the quickstart on a
  fresh clone (309 s; the test lines 128.6 and 133.6 s of 300 for 2 133 tests); `scripts/check.sh`
  (2 156 s); the version; the archive.
- *Failed*: step 5 alone, "re-measure", and so again when run once more on the same tree.
- *Its archive*: 14 119 920 bytes, SHA-256
  `ab9cd33f9096d21dec1687cc05021fa52c70ec23fa4ab316055b9cc55355dd0d`, superseded by the release
  tree's below.

**The release tree, ws-p13 7bf580be**: 88b60ca9 with WS-P13's §34.4 baseline (020e3707, a quiet
night, D156), WS-P13b's records of the moved rows (c8077624) and a CHANGELOG line for two of them
(7bf580be) — documents alone, so the Windows gate's other steps hold for it. *The Windows archive
of 7bf580be*, `scripts/package.sh` alone in a fresh work directory (2026-11-29 00:38 to 00:39): the
release build, a fresh image, the archive and its smoke test (`--version`, `run --eval '3 + 4'`
beside the executable and from an unrelated directory, `verify`) passed;
`manytalk-0.7.0-windows-x86_64.zip`, 14 120 183 bytes, SHA-256
`01794ea5dd44672959ab028b97304602fe072b5aa323bea0594e0c21162601e3` (local, not published).

**The release gate on ws-p13 7bf580be on the release machine** (`scripts/release-gate.sh --seeds
1000 --with-benches` in WS-P13's worktree, the tree clean before and after; started detached under
a limit of five hours, `tmp/locks/QUIET-WANTED` held for its whole run and step 5's rerun under the
measuring lock `tmp/locks/MEASURING`, no other slice on the machine; 2026-11-29 00:37:35 to
03:16:01, 2 h 38 min, exit 0, at 15 workers and cargo's default test threads, rustc 1.99.1
(58cf8f9c3 2026-10-13)): **every step passed.**

- Step 0 (five builds, 31 s each side by side; the image); the stage-6 gate (runs 6 557 s; the
  soak's 1 055 tests over 1000 parallel seeds on 15 workers, 925 passed and 130 skipped; all 240
  rows of stages 1 to 5 and all 290 of stages 1 to 6), the stage-7 gate (6 553 s; the differential
  check of 3 792 test outcomes, 65 traces and 400 workload runs, none disagreeing with the oracle;
  the soak under `--level0`, 973 passed and 82 skipped; all 292 rows) and the stage-8 gate (6 587 s;
  3 784 test outcomes, the trace check over 381 690 events; the soak under `--level0=broad`, 1 008
  passed and 47 skipped; all 300 rows), side by side.
- All 47 of step 1d's parts at 1, 4, 8 and 15 copy threads: the heap's tests (259 passed), the
  suite under both executors at each count, GC stress copying and compacting, every comparison
  with the oracle (the fixpoint's 4 080 collections equal at every count), every determinism leg,
  the verifying binary's four runs and the oversubscription soak (303 s).
- The fixpoint (9 208 methods, 10 517 blocks, 0 differences); the statement in six legs and the
  matrix; the browser checks, 16 of 16 legs; the quickstart on a fresh clone (256 s; the test
  lines 110.7 and 117.3 s of 300 for 2 133 tests); `scripts/check.sh` (2 203 s); the version.
- Step 5: the baseline of WS-P13 present and measured on an ancestor with nothing measured
  changed since, its recorded checks 10.19×, 9.00× and 5.83×, and the rerun of the regression rows
  on a quiet machine (CPU usage 2.2 %, under the measuring lock) 10.70×, 9.10× and 5.95×, every
  check holding (236 s).
- Step 9, the archive and its smoke test (`--version`, `run --eval '3 + 4'` beside the executable
  and from an unrelated directory, `verify`): `manytalk-0.7.0-macos-arm64.tar.gz` of 7bf580be,
  13 491 255 bytes, SHA-256 `8752555337907a7dad54007a62393a20aa311fd2c5ecdaeaf763ea4f33cacc51`
  (local, not published), with the Windows archive of 7bf580be above.

No log that left a machine held a session token. Nothing is left on the Windows machine: each
work directory removed after its run, no process of ours running. D157 marks this record and
ADR-033 Accepted as built at the acceptance; the integrator applies it with the release commit.

## Implementation notes of slice WS-MC5 (D160; 2026-11-29)

The MCP problems the administrator's Claude Code walkthrough of 0.7.0 found (D155's session,
stopped in its part 5; the administrator's decision D160: 0.7.0 released with them as a known
limit, "still problems with MCP that will be fixed in the next release"). Branch `ws-mc5` from
main 649ec2cf (v0.7.0), 2026-11-29 10:42 to 11:3x, on the release machine alone.

**1. A source beginning with a comment, written to a file the next start could not read** (since
0.1.0, slice WS-E8.1). `ToolSession >> patternAndBodyOf:selector:` took the pattern as the source's
first whitespace-separated words, one for a unary selector, two per keyword part: the browser's save
of `"Edited in the browser."` above `bid: aName` wrote `Farewell >> "Edited in [`, the reader took
everything up to that `[` as the pattern and scanned the body from inside the comment, and the next
start failed ("unterminated string in method body", at a line of the next method).

- *The split* goes by Kernel-Compiler's `Scanner` (the mirror of `mt_syntax::lexer`, which skips
  comments): the pattern's tokens — an identifier, an operator and an identifier, or a keyword and
  an identifier per part —, the source's own text from the first to the last when no comment lies
  between them (so every file 0.7.0 wrote renders the same), else the tokens joined by spaces. The
  comments before the pattern and between its parts head the body, each on an indented line of its
  own, in order (`movedComments:of:into:`; two the scanner reads for a doubled quote stay on one
  line). The method in the image keeps the source as typed; the file's — and the next build's —
  has the comment after the pattern: the same method, which a definition line holding the pattern
  alone requires. `+aNumber` and `at:i put:v`, which the word count also split wrongly, are split
  right.
- *The sweep for the same assumption.* mt_syntax's reader takes everything between `>>` and the
  first `[` as the pattern and parses it with the body, so a hand-written definition line may hold
  a comment without a `[`; `SourcesWriter >> selectorOfPattern:`, the cut's, read such a comment as
  the selector, so that a save into the file added the method a second time ("defined twice" at
  the next build): it now goes by the scanner too. `ClassDefinitionReader` reads class headers
  alone and `code.export` renders through `tonelOfMethod:of:`: nothing else splits a method.
- *A guard before every write* (`SourcesWriter >> text:readsBackAs:only:`): the file's new text is
  cut as the reader cuts it, every method it should hold must have its chunk under its side and
  selector, and the changed method's chunk must parse (Kernel-Compiler's `Parser`) as its
  selector; a text that does not read back is not written, the image keeping the change, the
  warning saying so. One parse a save; a whole file's chunks are checked by their keys.
- *The start that meets an unreadable file* — the decision the brief asked for: it still fails. A
  project's image is built from every file of its sources or from none (B.3, D2): serving the rest
  would leave the class out of the image while its file stays, and a later `define_class` of it
  would render the file afresh over the hand edit the user means to keep. Writer-made files can no
  longer be unreadable (the guard), so what remains is a hand edit or a merge, for which a failed
  start naming the file is the right answer. The reader's message now names the definition whose
  body did not end — `…/Farewell.class.st:25:12: unterminated string in method body, in the body
  of the method defined at line 18 (``Farewell >> "Edited in [``)` —, where 0.7.0 named only the
  later line where the scan gave up (`mt_syntax::tonel`'s `in_the_body_of`).
- *Tests*: `SourcesWriterTest` — a comment-first source and one with a comment between its keyword
  parts saved, cut back, each chunk parsing as its method with its comment, a second save writing
  nothing; a hand-written definition line's comments no selector; the guard refusing 0.7.0's
  rendering and taking today's —; `mcp.rs`'s save of both through `save_method` into a project's
  file, `manytalk build --project` reading it and `run --project` answering both sources with
  their comments (it fails on 0.7.0's corpus with the walkthrough's `Shape >> "Edited in [`);
  `mt-syntax`'s message test.

**2. The browser tab after a rewind or a restart.** Under the plugin's `browser` option
(`--web-port 0 --open`) every image drew its own page token and, at port 0, its own port; the
browser opened for the first image alone (WS-CC3), so after a rewind or a crash the tab opened
before stopped answering, no new one opened, and `/mcp` offers no **Reconnect** for a server that
stays connected. Of the brief's three ways the third is built — the old tab picks the new image up
—, since the page reconnects by itself with the URL it has (`web/app.js`, durable sessions): the
front draws the page's token once (16 bytes of entropy, as `serve`'s) and the start line hands it
to every child through the pipe (`pageToken`); a child names the port its listener bound and the
token (`pagePort`, `pageToken`) after every bind — its `ready` line at first, since the review
(S2) a line of its own, `{"page": …}`, a rewind's bind's too —, which the parent puts in every
later child's start line; a rewound image in the same child binds that port again. `McpStdio
browserToolsOn:token:writer:fallBack:` gives way to a free port when a kept one is taken — a port
the host kept alone, since the review (S1): a `--web-port` the command names fails the first start
as before —, under a fresh token — the tab's reconnection, its token among it, may have reached
the process that took the port —, and the host then opens the browser on the new URL
(`open_once`'s `kept`);
otherwise it opens nothing and says `… serve the page on port <n> again, under the same token`.
`--token-file` is written again with the same line. The token lives as long as the command, as
`serve --project --mcp`'s held tokens do (J5 (b)); unlike them, a port given up for a moment: a
local process that took it and gave it back before the new image bound it would hold a token that
still opens the page, which `SECURITY.md` states (the `browser` option is for a machine of one's
own, its launcher's argument showing the token anyway). *Tests*: the debug
supervisor test, renamed `the_browser_opens_once_and_its_page_outlives_a_rewind_and_a_restart`: the
page answers on the first URL after the rewind and after the crash's restart, the browser opened
once; `McpEndpointTest`'s fallback test (a held port gives way under a fresh token; a freed port
bound again under the kept one); the URL's unit test.

**3. A command-line plugin install** sets only the options its `--config` names; Claude Code said
"3 userConfig options not yet set" and an unset option's placeholder reaches the server's command
line unexpanded — for `manytalk`, the command itself. The documented `default` is "the value used
when the user provides nothing" in the configuration dialog; nothing in the documentation applies
it to an option a command-line install left unset, and the plugin's server cannot avoid its
command option without a launcher of its own, which Windows would need in another form: not built.
The guide's section 3.5 gives the install with all four options and `claude plugin configure`
(which lists `set` and `not set`, by Claude Code's documentation: not yet walked, a step of the
slice's session for the administrator) or `/plugin configure`; the troubleshooting table has the
row.

**4. `base` "absent".** Without the plugin's skills, over HTTP, Claude read "absent for a new
method" as "leave it out". The texts of `save_method`, `define_class` and `define_package` say the
string `"absent"`, in quotes, "never left out"; a write that leaves `base` out is refused
`badRequest` naming the reader whose base it takes and, where the target may be new, the string
(`McpTools baseHintOf:`), as `refusesBase:of:for:`'s refusals now do. `base` stays required
(K.4 item 3): a missing base is not taken for absent. *Test*: `McpEndpointTest
testAWriteWithoutItsBaseIsToldTheStringAbsent`.

**5. A checkpoint's label.** The walkthrough's session kept no trace, so whether Claude passed the
label cannot be read back; its journal shows why the label was lost either way: unit 1 closed at
09:26:49 with the intent `stop` (the turn's `Stop` hook), and nothing was journaled until 09:33:03
— the 4.1 prompt's checkpoint came in between, found nothing to close, and its intent was spent
with its label (J.5's "else the intents are spent with nothing to close"). A checkpoint that
carries a label now closes a unit even when nothing changed since the last, a point named on
request; one without a label closes nothing, as before (`closeUnitIfDue`), and the label's
argument text says so. *Test*: `journal.rs`'s
`a_labelled_checkpoint_names_a_unit_even_with_nothing_new_in_it`.

**6. The smaller ones.** The rewind's unit was chosen by number alone: `image_info`'s journal now
lists the session's last 8 closed units, newest first, each with its label, its time (`closedAt`,
UTC: a time of day as the notices' times at first, since the review the date too, ISO 8601) and its
intents — the host's recovery record carries the session's units (`journal.rs`'s `units_listed`,
`UNITS_LISTED`), and the endpoint adds each unit it closes (`noteClosedUnit:intents:label:`) —, and
`/manytalk:rewind-image [unit, or its label]` takes a label, reports the unit with its label and
time, and asks when the number given is not the unit described (since the review also when two
listed units carry the label, or none does). What Claude Code's own suggestion list shows is
Claude Code's. The script's terminals and 3.5's expected refusal are the script's (D155's), not
the product's.

**Found on the way: the page's answer and the model's repeated call.** `serve.rs`'s
`an_approval_is_answered_in_the_browser_page` and
`a_grant_is_given_listed_and_revoked_in_the_browser_page` failed in three of four full runs of the
suite on v0.7.0 itself on the release machine this morning (alone, and at the gates, they passed):
the repeated `save_method` after the tab's `approvals.answer` was asked again, `approvalPending`.
The listener queues the page's answer for the endpoint before it tells the tab
(`answerApproval:decision:presenting:`), but the carrier's round took the inbox's messages before
the endpoint's slice drained that queue, so a call that came in the same round met the approval
still unanswered. `McpHttp >> serveRound` and `McpEndpoint >> serveFrom:` (stdio, `--web-port`) now
take the queued answers before each message: an answer the user gave before the model's call decides
it. After it the suite passed five runs of five (four at the default threads, one at four threads,
where v0.7.0 failed both tests).

**After the review** (2026-11-29 11:5x to 12:15; no blocker, two should-fixes, six nits; the
reviewer split all 9 223 corpus sources byte for byte as 0.7.0 did and 20 cases of their own):

- *S1, a named port.* The fallback took any port that would not bind, the first start's included:
  a `--web-port 8796` another process held served on a free port, and a script dialling 8796 with
  the token of `--token-file` would hand a fresh valid token to the holder. Only a port the host
  kept gives way now — an earlier child's `pagePort`, or this child's own after its first image
  (`Body::port_kept`, the setup's `kept:`, `browserToolsOn:token:writer:fallBack:`); a named port
  held at the first start fails the start, as until 0.7.0, and `cli.md`'s `--web-port` row holds.
  Tests: `mcp.rs`'s `a_named_web_port_another_process_holds_fails_the_start`, `McpEndpointTest`'s
  `NetError` case.
- *S2, a rewind that gave way.* The ready line is a child's once, so a rewind that moved to a free
  port under a fresh token told the parent nothing: a later crash's child bound the first port
  under the first token — the one the fallback takes for learnt — and said the tab reconnects,
  while the tab was on the new port. The child now names the port and the token after every bind,
  a rewind's too, in a control line of its own (`{"page": …}`, `supervisor::PageLine`), which
  replaces the ready line's extras. Test (debug, `supervisor.rs`'s
  `a_rewind_that_gives_way_to_a_free_port_tells_the_next_child`): another process takes the port
  the moment the rewound image lets it go, the image gives way and opens the browser there, then
  a crash, and the new child serves the moved port under its token and opens nothing.
- *N1*: the rewind command asks the user when two listed units carry the label given, or none does
  (one older than the 8 listed: ask for its number); `closedAt` is ISO 8601, the date with the
  time. *N2*: `checkpoint` no longer claims `idempotentHint` — a labelled call closes a unit each
  time — (`McpJournalTest`'s hint row with it). *N3*: `units_listed` moved out of
  `parse_restart`'s doc comment. *N4*: K.8's long line wrapped. *N5*: that `claude plugin
  configure` labels options `set` and `not set` is Claude Code's documentation, not walked: the
  guide says so, and the administrator's session checks it. *N6*: the read-back guard refuses a
  text that holds a method twice, as the reader does, with a test.
- *Checks after the fixes* (each started under the lock test of `guarded.sh`, inside the same
  command): Web-Tools and Mcp-Server under both executors (313 tests each; the hint row fixed and
  McpJournalTest run again under both); `--test mcp` 21, `supervisor` 20 (2 debug-only, both
  passing in a debug build), `serve` 44, `journal` 13, the binary's unit tests 148; temporaries;
  `manytalk lint corpus`; clippy for macOS and Windows; rustdoc; rustfmt; `docs_check`,
  `cli_doc_check`, `embed.py --check`, `plugin_check` and its unit tests.

**The walkthrough's rest** — parts 5.5 to 6: the take-over's notice to a session attached before
the writer ends, 5.7's third start and kill, part 6's unanswered approval — is written for the
administrator's next session with these fixes in place (the slice's `claude-code-session.md`,
outside the repository).

**Documents**: the guide (3.5, section 2's option text, section 5, section 11's supervisor, the
troubleshooting table), `docs/use/cli.md` (`--token-file`, `--open`, the supervisor), the plugin's
`browser` option and the rewind command, the workflow skill's tool texts (`tools/plugin_check.py
--write`), ADR-021's notes of the slice, the CHANGELOG's `[Unreleased]`, the roadmap.

## Implementation notes of slice WS-K53 (ADR-035 D.3; 2026-12-01)

Two items of the backlog after 0.7.0, on branch `ws-k53` from main 9f42adc8 (the integrator's brief
of 2026-12-01, kept outside the repository), 00:05 to 00:33 on the release machine, its Windows
half on the administrator's Windows machine (00:27 to 00:32). D.3 is amended above as built.
Neither item needed a decision of the administrator.

**1. The token files a kill or a crash leaves** (0.7.0's known limit, since 0.5.0: "A crash,
`SIGKILL` and a console host that ends without its close event leave `serve`'s token files"). A
clean stop, `SIGINT`, `SIGTERM`, `SIGHUP` and a Windows console's events remove them (WS-MC3b,
WS-K38, WS-MC4); a kill left `<port>.mcp.token`, and the page's `--token-file`, holding a token
of a dead server, which `manytalk mcp header --port` handed a client for whatever listened on the
port next.

- *The holder's identity is a lock* (`crates/manytalk/src/token_holders.rs`). Each token file the
  commands write — `serve`'s MCP token's and `--token-file`, `manytalk mcp --web-port`'s
  `--token-file` — gets a holder record in the default token directory, `~/.manytalk/tokens/`:
  `<pid>-<nonce>.held` (the nonce 16 hex digits of operating-system entropy), which the writing
  process locks with `File::try_lock` — `flock` on POSIX, `LockFileEx` on Windows — and holds as
  long as the token file (`mcp::OwnFile`'s `holder`), and beside it `<pid>-<nonce>.holder`, the
  lines `manytalk token holder 1`, `pid <n>` and `file <page|mcp> <identity> <absolute path>`; no
  token. The system releases the lock with the process however it ended, so a lock a sweep can take
  is a holder that is gone; a process that took the dead holder's pid holds no lock on its record,
  and the pid is read for the notes alone. Both files are made by `mcp::create_private_file`, mode
  0600 in a directory made 0700 on POSIX, on Windows under the profile's owner-only ACL as the token
  files (WS-MC4). Two files because `LockFileEx` keeps every other process from reading the locked
  file — the project's lock's `mcp.held` beside `mcp.lock` (WS-K35) —, and a live record's content
  must be readable, so that a file it names is not taken for one whose holder cannot be told.
- *The identity* of the token file when written: on POSIX its device, inode, modification time (to
  the nanosecond) and length — a file system may give a new file the inode a removed one had
  (ext4 does) —; on Windows its creation and last-write times and its length, std having no stable
  file index there yet and NTFS giving a file made again under a removed one's name, within 15 s,
  the old creation time (its file-name tunnelling).
- *The sweep* (`token_holders::sweep`): for every `*.held` whose lock it takes, it removes each file
  the record names that is still the one written — a regular file, the same identity, holding
  what manytalk writes as that kind (`mcp::is_written_as`) —, then the record, then the lock file,
  holding the lock to the end so that two sweeps never act on one record; a lock it cannot take —
  held, or refused by the file system — keeps the record's files. A token file of the directory no
  live record names and that holds what manytalk writes is one whose holder cannot be told: left as
  it is, and named. It runs at every `serve` start (the front, before its own files are checked),
  every `manytalk mcp` start with `--web-port` (the front, before its checks), naming what it
  removed and what it left on standard error (`manytalk serve: removed <file>, a token file of
  process <pid> that ended without its stop (killed or crashed)`; `left <file>: which process wrote
  it cannot be told (manytalk 0.7.0 or earlier); remove it once no server of its port runs`), and,
  quietly, in `manytalk mcp header` and before every token file's write (`OwnFile::write_held`).
- *Before every write*, because a supervised `manytalk mcp`'s restarted child writes the page's
  token file again where the killed child's record still names it, perhaps with the inode the
  removed file had: the writer's sweep removes that record first, so that no gone holder's record
  names a live file.
- *`manytalk mcp header`* sweeps first; when the file it was asked for is among those removed it
  prints no header but `manytalk mcp header: the manytalk serve --mcp on port <n> (process <pid>)
  that wrote <file> ended without its stop (killed or crashed), so its token opens nothing; the file
  is removed: start the server again`, exit 1. A file no record names is read as before.
- *A file outside the default directory* — a `--token-file` anywhere, an `--mcp-token-file` — has
  its record in the default directory all the same, naming its absolute path, so the next start
  removes it too. Without a home directory nothing is recorded, as nothing was.
- *The tests' home*: `tests/common`'s `command_at` gives every command a test starts a scratch
  home of the test process (`HOME` and `USERPROFILE`), so that no test writes records into the
  user's real token directory or sweeps it; a test that names its own home sets both after.

*Known limits, stated.* (a) A sweep that has checked a gone holder's file removes it a moment later:
a new server that replaced the file at the same path in that moment loses its file — the window of
`OwnFile`'s own stop check, two processes on one path at one instant. (b) The token file is written
before its record: a kill between the two leaves a file whose holder cannot be told. (c) Microsoft's
page on `LockFileEx` (read 2026-12-01): when a process ends with a file locked "the locks are
unlocked by the operating system. However, the time it takes for the operating system to unlock
these locks depends upon available system resources" — a start in that moment leaves the files to
the next one. (d) A file system without locks, or no home directory, records nothing.

**Departure 1, a lock in place of the brief's example** ("a sidecar with the pid and the process's
start time"). A start time is no foreign function only through a process listing — `ps -o lstart=`
on macOS, PowerShell's `Get-Process` on Windows (`tasklist` shows none) —, a process per record per
sweep, too slow for a helper Claude Code runs on every connection, or else `GetProcessTimes`, a
foreign function of `kernel32` that ADR-007 does not list. The lock is told by the system at no
cost, needs nothing new, is the project's lock's own means (C.3; WS-K35), and is immune to a reused
pid by construction: the pid is not the identity.

**2. Release variants of WS-MC5's browser tests** (its re-check's nit). WS-MC5's two tests in
`tests/supervisor.rs` drive `--browser on` with the debug build's stub opener and are ignored in a
release build. Beside them, kept: `the_page_of_the_token_file_outlives_a_rewind_and_a_restart` and
`a_rewind_that_gives_way_writes_the_moved_page_to_the_token_file`, with `--web-port 0 --token-file
<file>` and no opener, run in every build. Each reads the page's URL from the file once standard
error says an image's bind wrote it (`page_of_file`, counting the note), checks the page answers,
and again after a `rewind_image` and after the child's crash and restart: the first on the same
port under the same token each time, the second on the port and fresh token the rewound image gave
way to while another process held the first port, which the restarted child serves again; both
check the clean stop removes the file and no token reaches standard error.

**Tests** (item 1). Unit (`token_holders`): a record read back and a foreign one naming nothing; a
live holder's file surviving a sweep, and once its lock is released — the handle dropped, as a
killed process's — removed with its record, the directory left empty, modes 0600; a reused pid (the
test's own, alive) with a free lock taken for gone; a later file at a gone holder's path kept and,
with a file nothing records, named; a file whose content is no longer manytalk's kept; `serve`'s
`the_two_tokens_never_share_a_file` with its records made and removed. `tests/serve.rs`'s
`the_token_files_of_a_killed_server_go_at_the_next_start`: a server killed (`Child::kill`, `SIGKILL`
or `TerminateProcess`) leaves both files; its records' pid rewritten to the test's own, a live
process — the reused pid simulated —; the next start removes both and names them with that pid; a
live server's files survive two other starts' sweeps and `mcp header`'s, its token still opening
`/mcp` and the helper printing it; a `manytalk mcp --web-port 0 --token-file` start removes a
killed server's files and names a 0.7.0 file; `mcp header --port` of a killed server refuses, exit
1, nothing on standard output, the file removed; a planted file of 0.7.0 left as it was and named.

**On Windows** (the administrator's Windows machine, quiet and the project's, D158; a work
directory of the slice's own, the branch as a git bundle, removed after; debug builds unless
named). At d101c8ce: `manytalk`'s unit tests 155 of 156 — the record's unit test named `/tmp/…`,
no absolute path there, fixed in 4494438e —, `tests/serve.rs` 40, `tests/mcp.rs` 16,
`tests/supervisor.rs` 23 (the two variants among them), all passing. At 4494438e: the unit tests
156; `the_token_files_of_a_killed_server_go_at_the_next_start` and the other token-file legs (4)
in a debug and a release build — `Child::kill` is `TerminateProcess` there, and the next start
found the killed server's lock released each time (limit (c) did not show); WS-MC5's two debug
tests and both variants (4) in a debug build, the variants (2) and `token_holders`' five in a
release build; all passing.

**Checks** (the release machine, each run under the lock test of the slice's guard, inside the
same command): debug — the binary's unit tests 154, `tests/serve.rs` 45, `tests/mcp.rs` 21,
`tests/supervisor.rs` 24 (WS-MC5's two debug-only tests and both variants among them),
`tests/cli.rs` 4; release — `token_holders`' five, the token-file legs of `tests/serve.rs` (7 with
the signals'), the variants (2; WS-MC5's two ignored as before); clippy (`-D warnings`, all
targets) of `manytalk` for macOS and `x86_64-pc-windows-msvc`; rustdoc (`-D warnings`) for both;
rustfmt; `tools/docs_check.py`, `tools/cli_doc_check.py` and their unit tests;
`tools/plugin_check.py --static`.

**Documents**: `docs/use/cli.md` (the section "Token files a kill leaves", `mcp header`'s refusal, the
`--token-file` rows, the endpoint's stop), the command line's help, `SECURITY.md`'s token lines, the
guide's troubleshooting rows, `docs/understand/architecture.md`, `docs/learn/getting-started.md`,
`docs/use/web-tools.md`, the roadmap's smaller items, the CHANGELOG's `[Unreleased]` under Fixed,
rustdoc (`token_holders`, `serve`'s and `mcp`'s module documentation).

**After the review** (the slice review and the integrator's message of 2026-12-01, 00:4x: merge; no
path removes a live server's token file, its live probe confirming the supervised `serve --project
--mcp`; one should-fix and four nits, all fixed).

- *Item 1, a sweep between the lock file's making and its lock.* A sweep — another start, or the
  helper Claude Code runs on every connection — could take the new `.held` file's lock in that
  instant and remove it; the writer then locked a removed file and wrote a record no sweep reads,
  so its files were taken for 0.7.0's at every start and, after a kill, never removed, the helper
  printing the dead token again. The lock file is now made as `<pid>-<nonce>.taking`, locked, the
  record written, and only then renamed `.held`; a sweep leaves a `.taking` alone while it is
  younger than a minute, and takes an older, unlocked one for a writer that ended before its rename.
  The test `a_sweep_racing_a_start_never_takes_its_record` runs a sweep, as another process, at that
  very instant (a test's hook between the making and the lock): it fails with the old order and
  passes now; `a_young_lock_file_being_taken_stays_and_a_stale_one_goes` beside it.
- *Nit 2*: a sweep leaves this process's own records alone (`OWN`, its names while each `Holder`
  lives), rather than rely on its own lock refusing it — std's lock per open file, which a network
  file system may not keep.
- *Nit 3*: a sweep trusts what it checked. The records directory must be a directory, not a link,
  and on POSIX one others may not write into (no group or other write), a directory that already
  existed included — else nothing is recorded there or removed; every file it reads — a lock file,
  a record, a token file — is opened only when the path names a regular file and the file opened is
  that one, for reading and writing, which on POSIX does not wait as a reading open of a FIFO
  would; a record must be on POSIX its directory owner's alone (mode without group or other bits)
  and at most 64 KiB is read. Test: `what_a_sweep_reads_is_checked` (a 0644 record naming nothing,
  FIFOs where a lock file, a record and a token file would be, a 0777 directory).
- *Nit 4*: the CHANGELOG and `docs/use/cli.md` said `manytalk mcp header` names what it removes; the
  starts name it, the helper removes it quietly, and the texts now say so.
- *Nit 5*: the tests' scratch home is one directory of the build, `manytalk-tests-home` in Cargo's
  `CARGO_TARGET_TMPDIR`, which the runs' own sweeps keep empty of what killed servers left, and
  nothing is left in the system's temporary directory.
- *Found on the way*: a process another test spawns holds a copy of every descriptor from its fork
  to its exec, so a lock its holder closed may outlive the close by that moment; a sweep then leaves
  the files to the next one. `a_live_holders_file_stays_and_a_gone_holders_goes` sweeps again until
  the lock is free (it failed 8 times in 30 beside the FIFO test, which spawns `mkfifo`, before).
- *Checks after the fixes* (at 5143b46f; the release machine, each run under the lock test of the
  slice's guard): debug — the binary's unit tests 157, `tests/serve.rs` 45, `tests/mcp.rs` 21,
  `tests/supervisor.rs` 24, `tests/cli.rs` 4; release — `token_holders`' eight, the token-file legs
  (7), the variants (2); clippy (`-D warnings`, all targets) for macOS and `x86_64-pc-windows-msvc`;
  rustdoc for both; rustfmt; `docs_check`, `cli_doc_check`. On the administrator's Windows machine
  (01:01 to 01:04, its work directory removed after): the unit tests 158 — `token_holders`' seven,
  the FIFO test being POSIX's —, `tests/serve.rs` 40, the page tests (4), and in a release build
  `token_holders`' seven, the token-file legs (4) and the variants (2), all passing: the lock file
  renamed while locked keeps its lock there too.

## Implementation notes of slice WS-CC4 (ADR-035 H; D170; 2026-12-04)

The administrator, 2026-12-04 16:42: the plugin's session starts its image under the reference
executor with one worker; the guide should say so and guide the change. On branch `ws-cc4` from
main 21490851, 16:47 to 16:58 on the release machine; documents and skills alone, no Rust and no
manifest changed.

- *The plugin's server passes no runtime option* (H.2's `.mcp.json`, as built since: the binary,
  `--project`, `--watch`, `--browser`, `--writer`), so `manytalk mcp` runs its default, the
  **reference executor**: one worker for every process, task scope, parallel collection and actor,
  every scheduling decision drawn from seed 1, and `--jit on` refused there (ADR-036 B.8). The
  integrator offered a plugin option for the executor; the administrator chose documentation only,
  with a hint that the user may ask Claude in the session to make the change and then reconnect
  (D170). `plugin.json` and `.mcp.json` are unchanged.
- *Read over stdio* (the slice's release binary, a scratch project, `initialize` then `image_info`,
  no port; every process stopped by its pid): no runtime option, `executor` `reference`,
  `workers` 1, `levelZero` `disabled`; `--workers 4`, `parallel` and 4; `--parallel`, `parallel`
  and 15 (16 cores); `--jit on` alone, exit status 2 before serving, standard error ``manytalk:
  `--jit on` needs the parallel executor (`--parallel` or `--workers <n>`): the reference executor
  runs no compiled code (ADR-036 B.8)`` and the help; `--parallel --jit on` and `--workers 4 --jit
  on` serve (`parallel`, 15 and 4). `image_info` names no JIT: compiled code is nothing a program
  observes (ADR-036 B.3). A writer and a second `manytalk mcp --workers 4` on one project: the
  second's `readOnly` is `process <the first's supervisor pid> — manytalk mcp, over stdio (a Claude
  Code session): work in that session, or stop it, to write`, `build/mcp.lock` holds that pid
  alone; after `SIGTERM` to it the second took writing over within seconds (`tookOverFrom`,
  `changesLost` 0).
- *The guidance's place*: `docs/use/claude-code.md` section 2's server bullet (the executor, D170, the
  pointer), **section 5.2 "More workers: the executor"** (the entry of one's own with `--workers N`
  or `--parallel` and `--jit on` beside either, the plugin's server or the plugin turned off as
  section 5.1 says, the hooks copied, the new server approved and reconnected or a new session,
  the hint — Claude writes the entry and the hooks, the user does the rest —, and what went wrong),
  section 5.1's list of flags, a pointer in section 4, two rows in section 9; `docs/use/cli.md`'s `mcp`
  section; the workflow skill's new section 11 (and its description), the concurrency skill's "In
  the live image".
- *What rests on a run, and what on Claude Code's documentation.* The TESSERA session changed an
  existing project entry's `args` (`--workers 4` appended) on 2026-12-04 at 16:29 and reconnected it
  in `/mcp`: Reconnect started the server with the new arguments, no new session, `image_info`
  `parallel` and 4 — the guide's "a later change of the workers takes a Reconnect". In that run the
  old server outlived the Reconnect and kept the project's lock, so the new one served read-only
  until the old supervisor had `SIGTERM`, then took over with nothing lost (slice WS-K63's defect,
  to be fixed on its own), and the browser tab stayed on the old server; both are in section 5.2.
  From Claude Code's documentation alone (its MCP and plugin pages, read 2026-12-04), not walked:
  the approval of a newly added project server, whether Reconnect takes a newly added entry (the
  guide: Reconnect, else a new session, which always takes it), turning the plugin's server off in
  `/mcp` or disabling the plugin locally with `/reload-plugins`, and `${CLAUDE_PROJECT_DIR:-.}` in a
  project's entry (the variable is set in the server's environment, not Claude Code's).

**Checks**: `tools/plugin_check.py` against the slice's release binary (all ten), `--static`,
`tools/docs_check.py`.

**After the review** (the independent review of c7035385, relayed by the integrator 2026-12-04
17:06: no substantive must-fix; one long line, five should-fixes and six notes, all fixed).

- *The writer and the watch task carried over*: the guide's entry copies `--writer` from
  `image_info`'s `writer` (left out where it is `null`, the option's `session`) and `--watch on`
  from its `watch`; the skill reads `writer`, `watch` and `project` there, and the binary and
  `--browser` from the plugin's server's command line, read only — its pid in `build/mcp.lock`,
  `ps -o command= -p <pid>` (read on the release machine: the binary as started and every
  argument, `--writer session` and an unexpanded `--watch` placeholder among them) or, on Windows,
  `Win32_Process`'s `CommandLine` through `Get-CimInstance` (Microsoft's class documentation; not
  run) —, else asks the user.
- *The hooks in the skill*: a reference of the workflow skill, `references/own-entry.md`, holds the
  entry, where each value comes from and the hooks block for `manytalk`, its inputs as
  `hooks/hooks.json`'s (`backgroundTasks`, `client` `${session_id}`), so that Claude has them in a
  project where the guide is not at hand.
- *Read-only after a Reconnect is not always the server before*: another session of the user's in
  the project, or the plugin's server where it was not turned off, reads the same; the guide, the
  skill and section 9's row name the condition before the process is ended, and say that
  `Stop-Process` on Windows ends it outright (the takeover follows either way).
- *Going back*: `manytalk` turned off in `/mcp` first, or a new session, since removing the entry
  stops no running server, which holds the project's lock.
- *The check*: `project` the project's name, not `null` (the kernel image).
- *Notes*: the duplicate rule as the MCP page has it (the arguments left open) in sections 5.1 and
  5.2; the JIT on Windows x86-64 alone, arm64 interpreted; the copied hooks apply at once (Claude
  Code's hooks page: a settings file's hooks are "normally picked up automatically by the file
  watcher") and fail without effect until `manytalk` connects; the bullet retitled; section 2's
  table and `docs/use/cli.md` name the plugin's `--watch` and `--writer` too.

## Implementation notes of slice WS-K64 (ADR-035 E.3; 2026-12-05)

TESSERA's finding of 2026-12-04, confirmed by the integrator: `manytalk test` read its selection
from the class table — every class below `TestCase` but `TestCase`, and the unary `test*` selectors
of the class and its superclasses below `TestCase` — and never sent `isAbstract` or `testSelectors`,
while `run_tests` selects through `TestRunner class >> testClassesIn:` (which skips `isAbstract`)
and `casesOf:selector:` (which sends `testSelectors`); a subclass narrowed to its own tests ran 24
tests for its 13 under `manytalk test`. Built on the branch `ws-j4-k64` from main 0a3e638f, after
WS-J4; revised after the independent review (2026-12-05 03:41).

- *The selection* (`crates/manytalk/src/test.rs`, `test_methods`): the candidates stay the class
  objects whose chain holds `TestCase`, `TestCase` left out (`TestCase allSubclasses`). For each,
  the metaclass's method lookup decides: a class whose metaclass finds an `isAbstract`,
  `testSelectors`, `selectors` or `withAllSuperclasses` other than the one `TestCase class` finds —
  an override in the class or in a superclass below `TestCase`, of the selection or of what its
  defaults send (the review's finding: a class-side `selectors` that left out its `testSlow*`
  methods split the two runners) — is sent `isAbstract` and, on `false`, `testSelectors` (then
  `asArray` when the answer is another collection, as `casesOf:selector:` enumerates any), in one
  process of its own under the session's executor, quietly, before the first test; every other
  class's answers are the defaults', read from the class table as `TestCase class >> isAbstract` and
  `testSelectors` compute them (not abstract; the unary `test*` selectors of every class of the
  chain but `TestCase`, the classes above it included, as `withAllSuperclasses` has them). A
  selection that fails — an unhandled exception, a time-out, an answer that is no Boolean, a
  selector that is no Symbol — is one entry named `Package.Class>>isAbstract` or
  `Package.Class>>testSelectors`, an `error` with the report, which runs no seed (`seeds_run` 0 in a
  soak's results file); it is never taken for the default. A selector answered twice is one test
  under both runners: `manytalk test` drops the repeat, and since the review `casesOf:selector:`
  does too.
- *The filters before the asking* (the review's second finding: two looping overrides made
  `--filter` of an unrelated class take 129 s in a debug build, and a filter naming a test of a
  class whose selection failed printed only "no test matches"): a class is asked only when a test of
  a selector its instances understand, with the category of the method that selector finds, would
  pass the project's filter and `--filter` (`Keep::might_keep`); an asked class's error entry is
  kept through both.
- *Why the defaults are read rather than run*: sending both selectors to every one of the kernel's
  204 classes took 8.7 s in a debug build and 0.25 s in a release build per `manytalk test`. With
  the defaults read, the lookups made by Symbol identity and each class's methods read once, the
  whole selection over the kernel takes 72 ms in a debug build, where the old reading took 31.7 s; a
  debug `manytalk test --project` of a few classes went from about 30 s to 5 s. Checked in scratch,
  not committed: over the kernel image no class overrides one of the four methods, every class's
  answers from the image equal the defaults read (204 classes, none differs), and the runner's
  selection equals the old reading's (the same 2 139 names and categories) and `run_tests`' —
  `TestRunner testClassesIn: nil` with each class's `testSelectors` — name for name.
- *The names, the order, the seeds and the results file* are as they were:
  `Package.Class>>selector`, sorted by name (E.3: the two runners sort alike), every seed, the same
  schema. One reading moved: the category of the method a test's selector finds — the extension
  package `--project` reads — is now that of the method dispatch finds, the class first; the old
  loop started at the root, against its own comment.
- *The test* (`tests/mcp.rs`'
  `both_runners_select_the_same_tests_honouring_the_class_side_overrides`): a project of nine test
  classes — an abstract one with a test method; a concrete subclass; its subclass narrowed by
  `testSelectors` to its own test, and a subclass of that, which inherits the narrowing; one whose
  `testSelectors` answers an `OrderedCollection` holding one selector twice; one whose class-side
  `selectors` leaves out its `testSlow*` methods; one whose `isAbstract` shows on the Transcript
  that it was asked; and a class and its subclass that override nothing — runs the same ten tests,
  each once (`run_tests`' `selected` is 10), under `manytalk test --project` and under `run_tests`
  in a workspace of `manytalk mcp --project`; main's runner fails it. Two more classes, one whose
  `testSelectors` signals and one whose `isAbstract` answers `nil`, then give `manytalk test` two
  `error` entries named after the selector while the ten tests pass; `--filter PicksPlainTest` runs
  its one test and asks no overriding class (the Transcript stays silent), and `--filter
  PicksBrokenTest>>testHidden` keeps the signalling class's error entry, as `--filter
  Picks-Tests.PicksBrokenTest>>testSelectors`, its printed name, does.
- *Left as it was*: `testClassesIn:` also skips a class not bound to its name (a retired version in
  a live image); `manytalk test` runs a freshly built image, whose 204 test classes are all bound,
  and does not test it. An application's test added to a kernel test class under its extension
  category (the review's n5 on slice WS-AP1) still runs under `manytalk test --project` alone:
  `run_tests`' default selection takes the application's packages' classes.
- *A recorded limit of the filters*: a class is asked when a test of a selector its instances
  understand, or one of its error entries by its printed name (`Package.Class>>isAbstract`,
  `>>testSelectors`; the re-review), would pass the filters. A test whose selector its instances do
  not understand — `testSelectors ^ #(#testGenerated)` beside an instance-side `doesNotUnderstand:`
  that answers it, which passes in a full run (the re-review's probe) — is therefore run by a
  `--filter` its class's name passes, but a `--filter` only its selector passes drops it, silently
  when another test matches. Asking every overriding class whatever the filter would bring back what
  the review found: an unrelated class's slow or looping override delaying every filtered run.

## Implementation notes of slice WS-K62 (the `SIGHUP` test under an ignored `SIGHUP`, 2026-12-05)

Slice WS-K62 (C.3; the administrator's decision D139) on branch `ws-k61` from main 0a3e638f, with
WS-K61 and WS-K63, on the shared Mac, nothing timed. `tests/mcp.rs`'
`sighup_stops_cleanly_while_an_evaluation_runs` (slice WS-K38) sends `SIGHUP` to a `manytalk mcp`
it started and waits ten seconds for its clean stop. Run under `nohup`, the test process ignores
`SIGHUP`; an ignored disposition is inherited across `exec`, and `manytalk mcp` keeps an ignored
`SIGHUP` ignored (D139), so the command never stopped and the test failed on its time limit,
naming nothing.

**The choice: the test asks first and fails, saying why.** Before it builds anything it asks whether
this process ignores `SIGHUP` — a `/bin/sleep` it starts, which inherits the disposition, outlives a
`SIGHUP` by ten seconds, the question `mt-platform`'s signal test and `serve`'s `SIGHUP` test
already ask (ten, as `serve.rs` waits, not two: a loaded machine may be slow to end the sleeper,
which must not read as an ignored signal — the slice's review) — and, if so, fails with `SIGHUP is
ignored in this process (nohup?): the manytalk mcp it starts inherits that and keeps it ignored
(D139), so this test cannot stop it with SIGHUP; run the tests with SIGHUP at its default, not under
nohup`. Resetting the disposition in the child instead would keep the test running under `nohup`,
but needs `Command::pre_exec` and `signal`, both `unsafe`, which ADR-007 keeps out of the `manytalk`
crate, and a shell cannot do it for the test: a non-interactive shell can neither trap nor reset a
signal ignored on its entry (POSIX). Failing rather than skipping: a skip would let a check under
`nohup` pass without ever testing WS-K38's catch of `SIGHUP`.

**Every test that sends `SIGHUP` or relies on its default** (looked over): `mt-platform`'s
`a_termination_signal_sets_the_flag_and_ends_nothing` and `serve.rs`'
`sighup_removes_the_token_files_and_ends_serve_as_before` ask the same question and test the
ignored path instead (D134, D139: the server keeps an ignored signal ignored), passing under an
ignored `SIGHUP`; `mcp.rs`' `an_ignored_sighup_stays_ignored_and_sigterm_still_stops_cleanly` sets
the ignored disposition itself (`trap '' HUP`) and needs none inherited; the supervisor's tests send
`SIGKILL` and `SIGSTOP` alone, and its child ignores `SIGHUP` by design (D127's handler, its flag
unread). `SIGINT` and `SIGTERM` need no question: `manytalk mcp` catches both whatever their
disposition (D127).

**Test**: the `mcp` test binary run with `SIGHUP` ignored (`perl -e '$SIG{HUP}="IGNORE"; exec
@ARGV'`, not `nohup`) on the filter `sighup`: `sighup_stops_cleanly_while_an_evaluation_runs` failed
after its probe's 10 s with the message above, and
`an_ignored_sighup_stays_ignored_and_sigterm_still_stops_cleanly` passed. Run plain, both passed
(the `SIGHUP` stop in 214 ms). Under the same ignored `SIGHUP`, `tests/serve.rs`'s
`sighup_removes_the_token_files_and_ends_serve_as_before` and `mt-platform`'s
`a_termination_signal_sets_the_flag_and_ends_nothing` saw it and passed, as before.

## Implementation notes of slice WS-K63 (the supervisor's wait after the input's end, 2026-12-05)

Slice WS-K63 (C.3, J.6; WS-RJ2's departure 7) on branch `ws-k61` from main 0a3e638f, with WS-K61
and WS-K62, on the shared Mac, nothing timed. The TESSERA session's run of 2026-12-04 (WS-CC4's
notes above, the guide's section 5.2): an old `manytalk mcp`, idle for 18 hours, outlived a `/mcp`
Reconnect and kept the project's lock until the administrator sent it `SIGTERM`. In
`Parent::serve`, after `Event::ClientEnd` (or a gone output), the parent's deadline —
`STOP_AFTER_INPUT` and a second — was pushed out at every turn of its loop while the child was not
hung and either still starting or not yet in its phase `stopping`. WS-RJ2's departure 7 counts the
end of the input's stop from the child's own input end, which comes only once the child has taken
every line queued before it (`channel::Inbox::ended`), so that what the client sent before closing
is answered. A child that serves on — its reporter's health lines coming, its slices ending — and
never begins its stop was never killed.

**Whether that was the run's cause is doubtful.** A supervisor past the end of its input did not
act on `SIGTERM`: `Parent::serve` read the termination flag only while it was not stopping. The old
server stopped on the administrator's `SIGTERM` with nothing lost, so, if that run's binary had
this supervisor, the old server had never seen its input end — Claude Code had not closed it, or
another process held the pipe's write end — and the bound below would not have acted. A server
whose input stays open is waited for by nothing in this slice; what the slice bounds is the
supervisor's own wait for an idle image.

**What landed** (`crates/manytalk/src/supervisor.rs`):

- **A bound on an idle child's stop**: the watchdog's new limit `stop` (`Limits::stop`, `stop=` in
  `MANYTALK_SUPERVISOR_LIMITS`). After the end of the input a child is idle while it serves (its
  health lines' phase `serving`), owes the client no answer (`Tracker::owes_answers`: every line it
  was sent answered, or cancelled by the client; below) and does no host work and no collection
  (`hostWork` and `round` false: a collection longer than `stop` after the last answer is no
  idleness, the re-review's point 4). One
  idle for `stop` without beginning its stop is killed as a hung one — `manytalk mcp: the image hung
  during its stop (idle after the end of the input, it did not begin its stop within 5 s)` — and the
  command exits 1, its lock released by the front as after every return. The count starts afresh
  whenever the child is not idle.
- **What the extension exists for is kept**: a child working through the lines queued before the
  end, in a long call or in host work, a child still starting (`!running.ready`, its build and load
  run to their end, C.3) and one building and loading again for a rewind (J.7) are waited for as
  before, as long as their health lines say they are alive; a child that began its stop keeps the
  deadline the extension gave it, its own limit from then, which the bound never shortens. A hang's
  verdict is unchanged at any time.
- **A signal after the end of the input bounds only the time without progress** (the re-review's
  point 1; the third review's design). The parent read the termination flag only while it was not
  stopping, so after the end of the input a `SIGTERM` did nothing: the reviewer's, 3 s after the
  end, was ignored and the server answered on for 22 s, and the guide's remedy, `kill <pid>`, could
  not end a child that owed an answer that never came. The cause was the order of the stop: the
  parent closed the child's input right after its `stop` line, so it could tell the child nothing
  more. Nothing in C.3 or D139 asks for it, and the parent now keeps the child's input open after
  the end's `stop` line. The re-review's version made a signal then the signal's stop at once: the
  child dropped the lines it had not taken and, busy past its 350 ms, was killed, the next start
  recovering and taking back answered saves. That was the wrong reading of a late signal. MCP's
  shutdown over stdio (the specification's *Lifecycle*, *Shutdown*: the client closes the server's
  input first, waits for the server to exit, sends `SIGTERM` if it does not exit within a reasonable
  time, and `SIGKILL` if it still does not) makes a `SIGTERM` after the end the second step of a
  clean shutdown, not a verdict that the server hung. Claude Code's timing for that sequence is not
  documented: the stop recorded under *The client* above begins with signals on macOS and Linux, and
  nothing says how long a client waits after closing the input. So after the end a signal starts a
  deadline (`Limits::progress`, `progress=` in `MANYTALK_SUPERVISOR_LIMITS`; 5 s, the stop's limit
  after the end of the input, tripled in a debug build as `stop` is — since the fourth review,
  below), restarted at every progress of a serving child: an answer of the child's (`is_answer`: a
  message with an `id` and no `method`), host work, a collection (`hostWork` and `round`, as the
  idle bound reads them). While the child progresses it is told nothing; once the deadline passes
  without progress the parent says so on standard error, sends the signal's `stop` line, closes the
  child's input and gives it the signal's limit from then, killing it when that passes, as the
  signal's stop before the end does. A child still starting or building and loading again (J.7) is
  waited for until it serves, the deadline counting from then; one that began its own stop keeps
  that stop's limit. What holds: the calls queued before the end finish as long as each answers
  within the limit, and the child then stops cleanly; a child owing an answer that never comes is
  ended within the limit and the signal's (about 5.5 s; 16 s in a debug build); a single call that
  runs longer without an answer, host work or a collection — a synchronous `save_method` or compile
  into a large class, which the carrier runs itself and which sends no frame meanwhile — is stopped,
  on an explicit signal alone: the fourth review found no temporary file left and the sources
  intact, and the next start offers its write for replay. A long `evaluate` or `run_tests` is no
  such call: it runs beside the carrier, so the queue drains, the child begins its own stop and
  cancels it before any signal (the fourth review measured exit 0 with one left as the last line). A
  signal before the end of the input is unchanged.
- **The fourth review's finding, the default changed**: the third review's default, the signal's
  limit and margin (500 ms), was too short. A `save_method` in an optimised build sends no frame and
  does no host work while it runs: 0.62 s into a class of 250 methods (300 KB, about a real project
  class's size), 1.1 s at 700 methods, 4.2 s at 1 500. Eight such saves queued and `SIGTERM` 1 s
  after the end: 3 answered, 5 dropped, exit 0; at 1 500 methods the save in flight was killed, exit
  1, and the next start recovered offering one entry for replay. The integrator's decision:
  `progress` defaults to the stop's limit, 5 s (tripled in a debug build), still set by `progress=`;
  answers, host work and collections restart it as before.
- **Every line the child owes is counted** (the re-review's points 2 and 3). The parent read the
  client's lines with the journal's strict reader, which refuses every number that is no `i64`: a
  request with a fraction anywhere (`"_meta":{"k63":1.5}`) went untracked, and the reviewer's 15
  such saves under `stop=1` were killed after 1.07 s, none answered, the file reverted at the next
  start. An answer with a fraction in its result left its request in flight for good, too. The
  supervisor now reads messages with `json::parse_message`, which reads what the endpoint's `Json`
  reads (RFC 8259: every number, a key named twice with the last one counting) and refuses what it
  refuses (a lone surrogate); the journal keeps its strict reader. A line the endpoint answers under
  an id the tracker does not key — no JSON text, too long, a batch, an `id` that is `null`, `true`,
  `{}`, `[]`, a fraction or an integer beyond an `i64`, a `method` that is no string, a `jsonrpc`
  that is not `"2.0"` — is counted (`Tracker::unkeyed`, `answered_unkeyed`, which follows
  `McpEndpoint>>receive:exchange:session:`) and owed until an answer comes that no tracked request
  takes: the endpoint answers each such line once, under `id` null or the id it was sent. A busy
  child owing such a line is never idle, and the count cannot outlive its answers. It could leak
  only for a line the parent cannot read that the endpoint reads as a notification or a response.
  The re-review's version had two: nesting beyond 128 levels, and a string with bytes that are not
  UTF-8, which the endpoint reads as U+FFFD (`SystemStdio class>>readLine` decodes the line so
  before `Json` reads it) and the parent's reader refused. Since the third review `parse_message`
  decodes a string's bytes as the endpoint does; the nesting is the one left. A stray answer (one to
  a request the client cancelled) takes one off early; a new child starts at none. Odd ids were
  tracked before and answered under `id` null, so owed for good.
- **The review's finding, fixed before the merge**: the slice's first version counted `stop` from
  the end while the child served. The carrier takes one line per synchronous `receive:`
  (`McpStdio`, `McpEndpoint>>serveFrom:`), so lines queued behind browsing calls or code changes
  wait, and host work inside a slice (the unit snapshot's syncs, `sourcesCompare`,
  `sourcesDiverged`) keeps the phase `serving`. That version killed a child still working: a kill
  writes no `stop` line, so the next start recovered as after a crash (J.4), back to the last
  closed unit, taking back saves already answered as done. The reviewer's reproduction (a debug
  build under load; 30 `save_method` calls piped, the input closed): under `stop=15` 13 saves were
  answered without error, the command exited 1 after 15 s and the next start recovered to unit 0
  (crash) offering 13 entries, no method on disk; under `stop=1000` all 30 were answered in 37.8 s,
  exit 0, no recovery, all 30 on disk. This note's first wording, that "an image that serves takes
  its queue in far less" than 5 s, was wrong.
- **Why the parent's own request tracker**: it knows every line it forwarded and every answer the
  child sent, so "owes an answer" needs no change to the health lines. It also covers one long
  synchronous call that sends no frame for longer than the bound — a `save_method` into a large
  class (the fourth review's correction: an evaluation or a `run_tests` run runs beside the carrier,
  and the child's own stop cancels it) —: its request stays unanswered, so the bound does not count.
  The review's other idea, restarting the count at every frame of the child's, would not have
  covered that call.
- **The bound: 5 s, tripled in a debug build** (`crate::mcp::STOP_AFTER_INPUT`, as every default
  time of the watchdog but `hold`'s). C.3 gives the image 5 s after the end of its input. The host
  loop asks `Inbox::ended` between two slices of 20 ms, so an idle image whose input ended begins
  its stop within a slice; idle for 5 s without beginning it, the end never reached the image.
- **Beside the plugin's timeout and Claude Code's**: the plugin's server `timeout` (1 560 000 ms,
  H.2) and Claude Code's idle window (30 minutes on stdio) bound the calls of a connected client;
  the bound counts only while no call is owed, so it neither shortens them nor stands in for them.
  Claude Code's own stop overtakes it: on macOS and Linux `SIGINT`, `SIGTERM` 100 ms later and
  `SIGKILL` 400 ms after that (the signal's stop, 350 ms, or the kill), on Windows standard input
  closed and the process tree ended 300 ms later.

**What the bound does not cover** (the review's point 2: only what the code guarantees):

- A child still starting is waited for without a bound (C.3).
- A child that owes an answer that never comes, a call stuck while its slices still end, is waited
  for as before the slice, until a signal, which ends it once `progress` passes without progress
  (above). The requests' deadlines run only while the client is connected: after the end's `stop`
  line the parent sends the child nothing but a signal's `stop`, no ping. Host work counts as
  progress, so a host call stuck after a signal is ended by the watchdog's `round` limit alone. The
  watchdog's silence and slice verdicts still end a child that falls silent or stops its slices.
- The bound lives in the parent. A parent killed outright after the end leaves its child to stop by
  itself, as every child does; one that never begins its stop is then ended by nothing. A child
  whose parent dies before the `stop` line ends at once, as before.
- **The rewind's race** (the review's point 3): a rewind's call stays unanswered until the next
  image answers it (`McpEndpoint`'s rewind leaves it to the next image), so the bound does not count
  during a rewind's file work. Only a rewind whose call the client cancelled before the end could
  meet the bound in its first file work (`mcp::body`, before `Phase::Building`, which reaches the
  parent up to 200 ms late); the next start's recovery covers that (J.4, J.7).

**The test seam** (none of the existing ones made an image that serves and never stops: the
`SIGSTOP` leg silences the child, a hang of its own; the scheduler's quanta keep the carrier
running beside any evaluation): `MANYTALK_SUPERVISED_IGNORES_STOP=1`, read by debug builds alone
(`supervisor::IGNORES_STOP_ENV`, as `MANYTALK_OPEN_STUB` is), makes a supervised child take no stop
from its parent's `stop` line and no death from the end of its pipe after it: it serves on, its
health lines going, the healthy image whose stop never comes. Should nobody kill it — a failed test
whose parent the test killed — it ends by itself two minutes after its pipe ended (the slice's
first run of the test without the bound left such a child, killed by its pid).

**Tests** (`tests/supervisor.rs`):

- `a_child_that_never_begins_its_stop_is_killed_within_the_bound`: `manytalk mcp --project` over a
  scratch copy of `examples/shapes` under `stop=2` and the knob; a call answered, the lock the
  parent's; standard input closed: the command exits 1 not before 2 s and well within 20 s (2.0 s
  here), standard error names the bound, `build/mcp.lock` is empty, the child's pid is gone
  (POSIX), and the next start, under `stop=2` without the knob, writes the project (`readOnly`
  `null`) and stops cleanly at the end of its input, exit 0; a release build, which reads no knob,
  skips it. With the bound disabled (a scratch edit) the first start never exited: the test failed
  on its minute's patience.
- `calls_queued_behind_the_end_of_the_input_all_land` (the review's case): twelve `save_method`
  calls in one write and the input closed at once, under `stop=1`: every save answered without
  error, exit 0 (13.8 s after the end here), and the next start recovers nothing and finds all
  twelve methods in the sources. With the first version's rule (a scratch edit) it failed: the child
  was killed 1.1 s after the end, the first save unanswered. Since the re-review the last six saves
  carry a fraction in their `_meta`, and a request whose id is `true` and a line that is no JSON
  follow them, both answered under `id` null: with the strict reader put back (a scratch edit) the
  child was killed 8.5 s after the end, save 107 unanswered. Its scratch folder is `queued-saves`:
  `queued`, its first name, is `a_queued_call_and_a_slow_one_are_no_hang_over_http`'s, and two tests
  of one process would share the folder.
- `a_signal_after_the_end_of_the_input_lets_a_working_child_finish` (the third review, POSIX):
  thirty saves queued, the last fifteen with a fraction in their `_meta`, and the input closed;
  `SIGTERM` once the first is answered, under the default `progress` (15 s in a debug build, since
  the fourth review; the third ran it under `progress=10`): each save answers within it while the
  thirty take about twice as long, so a deadline that no answer restarted would stop the child in
  the middle. Every save answered without error, exit 0 34.3 s after the signal, the lock released,
  and the next start recovers nothing and finds all thirty methods in the sources. With the
  re-review's rule put back (the signal's stop at the first turn, a scratch edit) the command exited
  1 1.0 s after the signal.
- `a_signal_after_the_end_of_the_input_ends_a_stuck_child_within_its_limit` (the third review,
  POSIX, a debug build's knob): a call answered, the input closed, `stop=60` so that the idle bound
  stays out of it, `progress=2` (set since the fourth review, whose default would be 15 s here),
  `SIGTERM` two seconds later: the parent says so twice — the signal, then no progress — and exits 1
  3.4 s after the signal, the lock released, the child gone. With the signal ignored after the end
  (a scratch edit) the command had not exited after the test's minute. The fourth review saw it fail
  once in six parallel runs under load (another session's image at 100 % CPU), exit 1 11.1 s after
  the signal with both lines written, over the 10 s bound then: the parent took about 9 s more than
  the limits to tell the child its stop, as if it had seen progress. Why is unverified: an idle
  child with the knob reported no answer, host work or collection for 20 s on a quiet machine, and
  six parallel runs under the old default all exited 2.5 s after the signal (a scratch print of
  every restart: none). A collection in the loaded child (`round` holds for 2 s after one) or late
  health lines are the candidates. The bound is 40 s now; the old behaviour never exits.
- Seen once, not kept as a test (a scratch test): the specification's sequence with a short wait —
  thirty saves queued and the input closed, `SIGTERM` once the first is answered, `SIGKILL` to the
  parent 400 ms later, Claude Code's gap between the two signals. The child, told nothing, took its
  second save to its end, could not write its answer (its output gone with the parent) and stopped
  cleanly at once (`stopped (after 133 slices); the last replies could not be written`), the other
  twenty-eight dropped untaken; the next start recovered nothing and found both saves in the
  sources. A child working on after its parent's death would write while the next start takes the
  project, so the output's end stopping it is right; a call the client never saw answered may or may
  not have landed, as after any lost connection.
- Unit tests: the limits read `stop`, `progress` and their defaults;
  `every_line_the_endpoint_answers_is_owed_until_its_answer` (a fraction in a request's `_meta` and
  in its answer, every kind of unkeyed line, notifications and the client's responses owed nothing,
  a stray answer no credit, a dead child's lines dropped, a notification with a byte that is not
  UTF-8 owed nothing); `json`'s `a_message_reads_every_json_text` (such a string read as U+FFFD).
  With the strict decoding put back (a scratch edit) both failed.

**Documents**: `docs/use/cli.md` (the stop under `mcp`, the rows of `stop` and `progress`, the knob
among the variables of test builds), the guide's section 5.2 and section 9's row (what a `kill` does
to a server whose input ended, and what ends nothing: an input left open, a supervisor killed
outright), the workflow skill's step 5 (ask `image_info` again after a few seconds before telling
the user to end the pid).

**Not changed, noted**: `serve --project --mcp`'s supervisor waits for its child's stop with the
hang's verdict alone, no deadline; its child's stop is bounded by its own body's grace
(`serve::GRACE`, 5 s) and reads the parent's stop flag directly, with no queue between, so the
case above does not arise there.

**On the administrator's Windows machine** (slice WS-W6, 2026-12-05, the whole `scripts/check.sh`
on main ca011c3f, debug test binaries, untimed): `tests/supervisor.rs` ran 25 of its 28 tests, all
passing. Among them `a_child_that_never_begins_its_stop_is_killed_within_the_bound`, whose kill
there is `TerminateProcess` (`Child::kill`; the test's check that the child is gone is POSIX's
alone), and `calls_queued_behind_the_end_of_the_input_all_land`. The two signal tests and
`a_hung_child_is_killed_and_restarted` are `cfg(unix)` and not built there; `tests/mcp.rs` ran 17 of
22, its five signal tests (slice WS-K62's among them) being macOS's and Linux's. The unit tests (the
limits, the tracker's unkeyed lines, the message reader) passed. A signal after the end of the
input on Windows — a console event — has no test.

## Implementation notes of slice WS-K89 (M0: the endpoint waits without polling, 2026-12-15)

Slice WS-K89 (the administrator's decision D189; round GC0's measure M0) on branch `ws-k89` from
main d69daec8. Until now `McpEndpoint >> serveFrom:` (stdio) and `McpHttp >> serveRound` (HTTP)
slept `pollMillis`, 20 ms, whenever a round found nothing to do, and every open workspace's durable
session did the same (`McpChannel >> hasInput:`, `ToolSession >> serveDetached`). WS-GC1 measured a
quiet image at four workers with the JIT on: 91.5 wake-ups a second, 26 s of CPU an hour for the
poll, 2.3 GB of garbage and 128 collections an hour, about 1 850 words a round, most of it the
closures and Contexts of `serveTasks`' scans.

**The cheap part.** `serveTasks` returns at once while no task and no approval is kept, and scans
the approvals only once the earliest of their expiries and browser holds has passed
(`approvalsDue`, dropped by `keep:`, `drop:how:`, `holdFor:approval:` and the tests'
`approvalNumbered:`; a deadline kept too early costs a scan, none is kept too late).

**The wait.** A round reads the process's event count first (`Processor eventCount`), looks at
every input, and with nothing to do waits for an event or its next deadline
(`awaitEventAfter:over:`, `Processor awaitEventAfter:forMillis:`), parked in the runtime on
`WaitReason::Sleep` (wait kind `#sleep`, as the poll's sleep was). An event is a signal, which
raises the count and wakes the process; the wait compares the count with the one read before the
look, so that a signal after the look ends it at once and a signal whose wake another park of the
round consumed (`wake_pending`, ADR-011 B.2) is still seen. The runtime's half is ADR-011's
amendment of the slice (the event count, the watched cells, `processAwaitEvent`, `futureWatch`) and
ADR-019's note (the choke point every store of a cell's value passes). Every input signals:

| Input | Signalled by |
|---|---|
| stdio's lines and the input's end | the line channel's feeder, with the queue locked (`channel::Inbox::set_waker`, set by the body for the serving process); a signal's or a broken output's end, which queues nothing, by the host loop at the slice that sees it |
| HTTP's inbox — a connection task's message, `#cancel`, `#gone`, `#delete`, the listener's `#end` | its put, a many-producer queue's, published by its transaction's commit (`McpHttp >> serve`: `inbox watchPuts`) |
| the Transcript's pieces, the change records, the browser page's cancels and answers | their queues' puts, each queue watched before its producer holds it (`start`, `adoptBrowserCancels`, `adoptBrowserApprovals`) |
| a workspace's replies and pushes, its notices (the watch tasks' completion), its evaluation's pid (a cancel waiting to be handed), a test run's tests done, the request queue's room | the outbox's, the notice queue's puts, control cells 3 and 5, the request queue's takes (`McpWorkspace >> watchQueues`, in the endpoint's process before the front process holds a reference) |
| a workspace's front process's end (retired, cancelled, failed) | its settlement (`Future >> watchSettlement`; ADR-011's `wake_all` raises the waiters' counts) |

The deadlines are `nextDeadline`'s: the host's floor while this process serves read-only (K.7's
two seconds), the approvals' (`approvalsDue`), each task's deadline or purge (`McpTask >> dueAt`),
each workspace's idle close when nothing of it runs, a call's limit unless it is being cancelled,
an evaluation's next progress notification (`McpCall >> progressDueAt:`), a closing workspace's
grace. Everything else a slice does follows an event.

**The backstop and its canary** (the integrator's condition 1 of 2026-12-15). No wait lasts longer than `backstopMillis`,
1 s: a signal that never came — a store path that published without announcing — delays a request
by a second at most. A timeout of a wait its deadline bounded is a deadline's (on the monotonic clock never before it; on
the reference executor's virtual clock as soon as nothing else can run): the round looks again. Any
other timeout is the backstop's, which looks at every input without allocating (`probe:`: inlined
loops alone, a queue's two counters read without a transaction, `SharedQueue >> looksEmpty`, the
reply futures taken once, `EvaluatorRequest >> observation`),
and work found there ends the wait; when the event count has not moved by the end of the round
that took it — a late signal, from a publication on another worker between its release and its
announcement, has moved it —, it was a missed wake: counted (`missedWakes`) and named on the
Transcript, which `manytalk mcp` copies to standard error. The tests' loops and the measuring runs
require it to stay zero (`McpEndpointTest >> loopOver:until:`). A quiet image therefore wakes once a
second, allocating nothing.

**The workspaces' sessions** (the integrator's message of 2026-12-15, slice WS-K92's finding). A durable `ToolSession`
over a connection that signals its input (`McpChannel >> signalsInput`; `ToolSession >>
waitsForEvents`) waits the same way: its slice reads the count, and with no request on the channel
it waits (`awaitEvent`, its own backstop and canary) for the channel's requests, the listener's
requests, the actors its evaluator shares, its evaluator's answers (each forwarded request's future
watched) and every queue its pump takes (`watched:`); detached, for the same or its grace's end,
which is no deadline while an evaluation it forwarded runs. Every queue it watches is kept in one
list (`watchedQueues`), from which its backstop's look takes the queues (`probe`), so that the
slice and the look cannot drift apart. A slice that delivered an answer looks again before it
waits, as the endpoint's busy round does. A browser tab's session polls its socket as before.

**Figures** (WS-GC1's form: a quiet image with one workspace open, its 900 s between two browse
calls, the replay driver over `manytalk mcp` on the gc-timeline measuring build; WS-GC1's binary
over d69daec8's corpus against the slice's, four images side by side, untimed, 2026-12-15; the
slice's build before the review's fixes — the `WATCHED` bit, the withdrawal at a process's end —,
which change no idle path):

| | reference, before | reference, after | 4 workers JIT on, before | after |
|---|---|---|---|---|
| wake-ups of the image a second | 36.7 | 1.2 | 89.8 | 2.0 |
| the image's CPU an hour | 31.7 s | 2.8 s | 75.1 s | 39.2 s |
| words allocated in the 900 s | 60.1 M | 0 | 76.5 M | 0 |
| collections an hour | 100 | 0 | 128 | 0 |

The wake-ups left are the backstops', the endpoint's and the workspace's session's, once a second
each; the CPU left at four workers is the parallel executors' idle slice (2 ms, Rust, no Smalltalk
runs; WS-GC1's 43 s an hour). No missed wake in any run.

**Latency** (WS-GC1's replays, `--workers 4 --jit on`, WS-GC1's binary against the slice's final
build, side by side, untimed, 2026-12-15 09:14–09:18, the Mac awake on AC — no sleep in
`pmset -g log` from its full wake at 09:11:47 —, D150's form: the administrator at the Mac, the
total CPU 12.6 % before and 7.2 % after; a first run at 07:31 fell into the Mac's sleep with its
lid closed and is void): every request answered, no error, no missed wake, the latency lower in
every replay — TESSERA's recorded sequence (200 calls, its gaps capped at 2 s) p50 40.0 →
18.3 ms, p90 65.4 → 42.8 ms; the browse mix (100 calls a second apart) p50 22.5 → 10.1 ms, p90
121.3 → 97.8 ms; the edit mix p50 40.5 → 21.5 ms, p90 64.2 → 46.1 ms; the eval mix p50 60.8 →
11.9 ms, p90 93.9 → 48.7 ms: a reply no longer waits for the endpoint's or the session's next
20 ms poll. The cost of the announcement on the hot paths, measured in two holds,
is within noise (ADR-019's note of the slice; `RESULTS.md`, "WS-K89").

**Tests.** Each input's signal, on the reference executor's virtual clock, where a wait nothing
signals lasts to its deadline the moment nothing else can run (`McpEndpointTest >> loopOver:until:`
drives the round, `serveRoundOf:`, and the wait apart and refuses a wait that ended at a deadline or
the backstop; `backstopEnds:` ends such a wait): `testTheLoopWaitsForTheHostsLine`,
`testTheLoopEndsAtTheInputsEnd`, `testTheLoopWaitsForTheTranscript`,
`testTheLoopWaitsForAChangeRecordAndANotice`, `testTheLoopWaitsForAWorkspacesReply`,
`testTheLoopHandsACancelWhenTheEvaluationsPidIsRecorded`,
`testTheLoopForgetsAClosedWorkspaceWhenItsFrontProcessEnds`, `testTheLoopTakesThePagesAnswerBySignal`,
`testTheNextDeadlineNamesEveryTimeSource`, `testAQuietLoopsBackstopFindsNothing`,
`testAWorkspacesSessionWaitsForItsRequestAndItsEvaluatorsAnswer` (the session's own waits, through
`ToolSession >> backstopEnds:`, and its retirement when closed during an evaluation),
`testAWorkspacesSessionsBackstopLooksAtEveryQueueItsSliceTakes`; `McpHttpTest >>
testTheCarriersLoopWaitsForAnExchangeAndTheEnd` (a many-producer put, the listener's end);
`SharedQueueTest`'s two watch tests (an ordinary and a committed put, a take); the runtime's in
Rust: `mt-authority`'s choke point over its six paths and the order (a reversed `write_cell` fails
it), the registry's purge, the `WATCHED` bit's life (set, cleared by the last withdrawal, a stale
one cleared by the next store); `mt-facilities`' a watcher's registrations withdrawn at its end; `mt-sched`'s count, signal and withdrawn timer; `mt-facilities`'
`tests/events.rs` (a put ends a wait of 100 s at 50 ms, a deadline, an unwatched put, a signal whose
wake a sleep consumed, cells watched one by one or whole); the channel's waker with the queue held;
and `crates/manytalk/tests/mcp.rs`, whose every run that exits refuses the canary's line on
standard error.

**What still waits by polling** (left for later slices): a browser tab's session (`stepIfInput`'s
`hasInput:` on its socket, `pollTimeoutMillis`, while a tab is open); an HTTP exchange's connection
task while its reply is awaited (`McpHttpExchange >> await`, the socket's close every 20 ms) and a
connection task's wait for a request head (`ConnectionTask >> awaitRequestHead`); `awaitClosing`'s
10 ms at the stop; the host loop's 20 ms slices and the executors' idle slices (20 ms, 2 ms
parallel), which run no Smalltalk; the floor's look every two seconds while this process serves
read-only (K.8's design).

## Implementation notes of slice WS-LIM (E.3, E.4; 2026-12-23)

**The defect.** Since ADR-003's amendment of slice WS-EN a cancellation waits for the cleanup of an
`ensure:` that has begun, however its receiver ended (§8.3). Every caller that cancels and then
waits for the settlement therefore waited for ever beside a cleanup that never ends: `evaluate` and
`inspect` past their limits, a client's cancel (its call stayed in flight, so that no quiet point
came), `run_tests` past a test's limit and past the cap, and a browser tab's evaluation and test
run. For a cleanup after an error, `^` or the cancellation itself this was so in every release. A
cancelled turn could also go on outside a cleanup, until slice NF1 (2026-12-24, ADR-003's
amendment): where an error in its cleanup made a task scope, a parallel collection or a transaction
fail, the turn could handle that failure. The session cannot tell a turn in a cleanup from one that
has not reached its next cancellation point, so its answers say that the turn was asked to stop and is
still running as process *n*, perhaps in a cleanup, and claim no more.

**One grace, in one place.** `ToolSession`, the front process of a workspace or a tab, holds the
evaluator's requests, so it alone counts: `EvaluatorRequest` keeps when it was cancelled first
(`cancelledMillis`), and a slice that finds the running one cancelled `cancelGraceMillis` ago, 5 s,
gives it up (`giveUp:`): it answers the request itself, `evaluationCancelled` with `stillRunning: [{
pid, process }]`, and keeps the turn as `lingering`. The end of the grace is among the session's
deadlines (`nextDeadline`), the turn's end the signal it was (WS-K89). The endpoint words what the
session said: `timeout`, naming the limit, for a call past it, with `stillRunning` passed on;
nothing for a client's own cancel, whose call leaves the calls in flight then.

**A call of several requests** is cancelled whole. `inspect` sends four, `release` one for each
handle, and until the review of the slice the endpoint handed one cancel for a call, which met the
request that ran: an object that prints for ever, and whose fields do, was stopped in the first and
went on in the second, with no limit and beyond every further cancel. The endpoint has one call at a
time in a workspace's session and numbers its requests upwards, so `SessionRequest
cancelEvaluation:through:` carries the number of the last one sent, and the session cancels the
requests from the last to the first, so those behind the running one before they run and that one
at the end, and refuses one it has not read yet (`ToolSession >> cancelRequestsFrom:through:in:`), all at
one moment, from which the grace counts. The order matters: the evaluator takes the next request as
soon as the running one has ended. Until 2026-12-28 the session began with the running one, and on
another worker the next could begin before its own cancel came; it ended at once then
(`ToolSessionTest >> testACancelReachesTheRunningRequestLast`). The
endpoint need not wait for the turn's pid any more. So a cancel may come before a turn has recorded
its pid, or just after, and the evaluator writes the pid inside the block whose cleanup clears it
(`ToolEvaluator >> recordingTurn:`); one left there would keep the workspace busy for good. A cancel
may also come after its call's answer, when the next call is in the session already: requests with a
higher number are left alone. The limit, the client's cancel, `cancel_evaluation`, a tab's cancel
and `close_workspace` all go this way.

**The next call** is refused at once, `evaluatorBusy` with `stillRunning`, as are the requests
already queued behind the turn; this is the smaller change against a second evaluator, and one call
at a time per workspace (E.4) stays as it is: the evaluator is still in the turn. What the front
process answers by itself goes on. When the turn ends, the session forgets it — the answer is
dropped, since the request has its reply — and evaluates again; the journal's entry is the turn's
own (`#cancelled`, J.9), written once, at the turn's end. A turn found ended is answered as it
ended, however long ago the grace passed, because the slice looks at the end first; so exactly one
reply is sent whichever comes first. A cancel of a turn already given up is passed on to it again; it
has no effect on one in a cleanup.

**What a cancel's answer says.** `cancel_evaluation` of a turn its session has given up answers
`cancelled: false` with `stillRunning`: it was asked again and still ran. `close_workspace` names
the process it asked to stop and does not wait to see it end, which most do at once; its text says
no more. For a browser tab's turn `cancel_evaluation` goes through the listener, which does not know
whether the tab's session gave the turn up, and answers as before.

**A slow but healthy cleanup** of more than 5 s, for which the caller waited until now, looks to the
caller like one that never ends: `timeout` (or `evaluationCancelled`) with `stillRunning` after the
grace, and `evaluatorBusy` for what is asked of the workspace before the cleanup ends. It is not
harmed: it runs to its end, its effects are the evaluation's and are journaled, and the workspace is
free by itself afterwards. Only the word that it ended reaches nobody; `diagnostics`, or the next
evaluation, tells.

**A cleanup that fails after the cancel.** The turn ends as that failure, which retains the
cancellation; the session's own handler (`evaluate:id:`) stands outside the cleanup and is not asked
(slice NF1, ADR-003's amendment; the handler kept the error until then). The front process reads the
turn's outcome (`ToolSession >> wasCancelled:`) and answers as for a cancelled turn, with the failure's
text as `failure`, a browser tab's session as well; the journal's entry, which a cleanup of the turn
writes, says `#cancelled` and has no text. `TestRunner` records a test that ends so as one cancelled at
its limit. A cancel that comes
while a cleanup runs which had begun by itself waits for that cleanup's end; when the cleanup then
failed, the cancel was accepted between the note that the entry was written and its writing, and the
journal had none. The evaluation has an explicit cancellation point at its end now
(`checkCancellation`), and the one entry is written in a cleanup, for a test run too. A cancel is
still accepted between the entry and the turn's end, so the entry can say `#succeeded` where the
reply says `evaluationCancelled` or `timeout`: the journal tells what ran. And since a cleanup
writes the entry, a recorder that hangs keeps a cancel from ending the turn, which is then given up
after the grace. A workspace's evaluator leaves the text in the control cell's thirteenth cell as
well, from which the front process adds `failure` to the error it answers; a tab's control cell has
no room for it, and a turn already given up has its answer, so there the journal alone tells. A test
run's handler only kept the failure already; its entry has counts and no text. An inspection has no
entry.

**Closing and stopping.** `close_workspace` answers at once, as before, now with `stillRunning` when
a turn ran at the close. A session with a turn given up counts as evaluating nothing, so its front
process retires and the endpoint forgets the workspace; the evaluator actor stays closing until its
turn ends (ADR-017 E.2), visible in the Processes view. The endpoint's stop (`stop`, `awaitClosing`)
waits for the front processes alone, each cancelled when its own grace has passed, and so does the
server's: `manytalk mcp` and `serve --mcp` end beside such turns. A workspace that lingers is busy:
it is not closed for being idle, and a ninth `open_workspace` names it among those to close.

**A test's cleanup** (E.3). `TestRunner` waits for a test through a task it can cancel
(`hasSettled:within:`), since its own wait may stand in a cleanup, where it is no cancellation point
(§8.4). It cancels a test at its limit, or when the run itself is cancelled, and gives it 2 s
(`graceMillis:`; a session forwards two fifths of its own grace, so that a cancelled run answers
within that). A test that has not ended is an error naming the limit and the process, with the
failure it had before if it had one; the run goes on beside it. It looks for the process until the
diagnostics show it, for half a second at most: beside many computing processes a look takes long. A
process on its way between a queue and a worker is shown for a moment without its name, and most
tests give theirs none; the row's steps tell the two apart, none for the first. (Taking the second
for the first cost every such test a thousand looks.) The tests left are noted in the control cell
as each is left, so that the reply of a run that is itself given up names them too. `test.run` and
the partial counts of a run its cap ended list `stillRunning: [{ test, pid, process }]`: a later
test of the run may fail because of what a left one still does, and is to be told by that. No test
is run again and no session started afresh; that stays `manytalk test`'s (WS-K77), whose grace and
fresh session hold for a test that waits or computes in its cleanup for ever, looked at under both
executors and left as they are.

**Bounds.** 1 500 s and the grace stay under the plugin's `timeout` of 1 560 s and the 30 idle
minutes of stdio; 240 s and the grace under HTTP's five minutes; and the grace under the
supervisor's margin of 30 s (J.6), after which it asks for the endpoint's health, which answers. The
toolset stays 2: a tag, a field and texts are added, none renamed.

**Tests.** The grace is settable, `McpEndpoint >> cancelGraceMillis:` beside `millisPerSecond:`; the
suites that cancel a turn that can end give it two minutes, so that a busy machine turns none into
`stillRunning`. `LastingCleanupFixture` holds a cleanup, waiting or computing, until the test
releases it. `McpEndpointTest`, `ToolSessionTest` and `TestRunnerTest` have the points above; one
test releases the cleanup at about the moment the session gives the turn up, 24 times, and finds one
reply, a free evaluator and one entry of the journal each time. `crates/manytalk/tests/mcp.rs` has
`evaluate`, a client's cancel, `run_tests`, `close_workspace`, the return of the workspace and the
end of the input over real pipes; `serve.rs` a tab's evaluation, a tab's test run, a call of `/mcp`
and the stop of `serve --mcp`; each with both kinds of cleanup, under both executors.

## Notes on an evaluation that waits at its error (D243, D267; 2026-12-31)

*First slice: the session. Second slice, at the end: the MCP tool and the supervisor's part; third: the page ("The page", below). The
protocol, field by field, is in [the web tools' page](../../understand/architecture/web-protocol.md#an-evaluation-that-waits-at-its-error).*

**The decision.** `eval.evaluate { …, waitAtError: true }` waits at an error that leaves a choice until somebody chooses:
a restart, a value, the message once more, or giving up. It is the evaluation's own process that waits, in the handler that
`ToolSession >> evaluate:id:` has always had, above the signal and with nothing unwound; and that process makes the
transfer. So this needs neither a debug authority nor a protocol between processes about frames. It takes nothing from
the debugger, which stays planned (ADR-021 D.5, D269).

**Why not an offer** (ADR-041). A supervised child would have to run the evaluation, whose turn owns the inspector's
objects; an actor request has no offer channel (§19.12.12); and an offer lists the restarts that are declared for
strangers, while a person at the workspace may choose any.

**The call returns.** The reply to `eval.evaluate` is `result { waiting }`; no call stays open for ten minutes. The turn goes
on, and the front process keeps its `EvaluatorRequest`, whose reply now answers the `eval.choose` that comes. An end that
nobody's call waits for, by the time or a cancel, is an `eval.completed`, as after a reload.

**The parts.**

- `EvaluationWait` is where the two processes meet: nine cells of a `SharedStorage` and a `SharedQueue`. The front process makes
  it at the first `waitAtError` of a session and sends the evaluator its reference, so that a session that never asks for a
  wait has no cell, no message and no watch more than before.
- `EvaluationQuestion`, in the evaluator's turn, decides whether there is something to choose, describes the error, waits,
  reads the choice and answers the block that makes the transfer. The handler clears its failure first and makes the transfer
  last; a failure in between gives up.
- `EvaluatorRequest` knows the wait and whether a call of a client is open.

**Exactly one end.** A wait has a number and is open while the first cell holds it. A choice is put into the second cell and closes
nothing: the evaluation reads it, refuses it or closes the wait by it. The time closes the wait only while no choice lies there;
a cancel closes it whatever lies there. Each step is a transaction over the cells, so the second of any two finds what the first
left. The front process handles a choice, a cancel and a reload one after another; only the time is the evaluation's.

**Exactly one reply.** The request that the evaluation answers next is a cell as well, written in the transaction that puts the
choice. So the front process, which learns there whether the choice was put, and the evaluation name the same request, whether
the choice is then taken, refused or never read. Four rules give the table:

1. A request has one open call at most. The reply closes it, one that tells of a wait too, and `eval.choose` opens the next. What comes
   while none is open, or for a page that has gone, goes to the attached page as an event, or waits for the next page.
2. The front process tells of a wait only while it holds it (`hold:`): the time cannot end it meanwhile. A wait that is over by then
   is told to nobody, and the evaluation's end is the reply.
3. What was sent before the evaluation has run and is answered first, with what it came to. What is queued behind has not begun, since the
   held wait keeps the evaluator, and only so may it be refused as not run.
4. Whoever gives up does so for good. After the time, `giveUp` or an error with nothing to choose, a cleanup block that fails on
   the way out asks nobody (`hasGivenUp`). After a cancel, the end of the session or of the grace period no wait of the evaluation
   opens any more (`endThrough:`, `endAll`), wherever it stands; an error in a cleanup block would otherwise wait out the limit.

*E* is the request `eval.evaluate`, answered with `waiting`; *X* the `eval.choose` that is put; *R* another request for the evaluator.
"The end" is the value, the failure, or the next `waiting`.

| First, then | *X* | *E*'s evaluation, when no call is open | Others |
|---|---|---|---|
| choice, time | the evaluation: the end. The time cannot end a wait with a choice in it | | |
| choice that is refused, time | the front process: `badRequest`; or the end, if the wait is over before it looks | `eval.completed` after a `badRequest` | |
| time, choice | the front process: `evaluationNotWaiting` | `eval.completed`, the failure | |
| choice, choice | the evaluation: the end | | the second `eval.choose`: `evaluationNotWaiting` |
| choice, cancel | the front process: `evaluationCancelled`; the end, if the evaluation had come to it | | |
| cancel, choice | the front process: `evaluationNotWaiting` | `eval.completed`, `evaluationCancelled` | |
| time, cancel and cancel, time | | one `eval.completed`: `evaluationCancelled` if the cancel found the turn running, else the failure | |
| any, cancel, the grace of a cancelled turn over | the front process: `evaluationCancelled` with `stillRunning` | the same as `eval.completed`; the turn's own answer is dropped | |
| choice, reload or detach | nobody: its page has gone | to the next page: `eval.completed`, or the wait as `eval.waiting` or in `session.attached` | |
| reload, choice | the evaluation, on the new connection | | |
| reload or detach, time or cancel | | `eval.completed`, kept for the next page | |
| detach, the session's grace over | | gives up: `eval.completed`, kept | |
| *R* sent before *E* | | | *R* first, with its own result; then *E* |
| *R* behind *E*, or while it waits | | | *R*: `evaluationWaiting` |
| time, then *R*, *E*'s end not yet there | | `eval.completed` | *R* runs after the evaluation; its cancel reaches the turn that holds it |
| *R* after a choice | the evaluation: the end | | *R* runs after the evaluation, or gets `evaluationWaiting` if that waits again |
| time over before the front process looks, *R* behind | | *E* itself gets the end, no `waiting` | *R* runs and is answered |
| any, finish | nobody: the connection closes | nobody; the turn ends | |

`EvaluationWaitTest` goes through the pairs of choice, choice that is refused, time, cancel, finish, reload, detach and a second request,
each with 0, 1 and 40 slices of the session between the two, and counts the replies and the ends.

**A cleanup masks a cancellation** (§8.3), so a request to cancel alone does not end a wait in a cleanup block. The front process
therefore cancels the turn and then ends its waits, in this order: the evaluation finds the wait closed, gives up, and is
cancelled at the explicit point behind it. The end of the session does the same.

**The wait** is `Processor awaitEventAfter:forMillis:` over a watch of the cells, not a poll; no worker is held. A session that waits
for events hears of it as of every queue that it watches (`watched:`).

**Sending again.** `MessageNotUnderstood >> sendAgain` unwinds to the failed send and evaluates `message sendTo: receiver` there,
through `exceptionResumeEvaluating` (`resignalAs:`'s primitive). It works after `pass` and `outer` and in a cleanup block. It is
offered only while the receiver's class finds no method: a send to `super` that failed isn't recorded as one, and the class's own
method would run in its place. An object keeps the class that it has: a method of a new version of it reaches no old instance, and the
evaluation waits again.

**The value** is read by the compiler's scanner, never compiled: the waiting process would show its locals to an expression
(`thisContext`). A handle names an object of the workspace's table, which is the evaluator's. The question allocates in the
evaluator's own domain, whichever region the program has selected: there an Array with such an object could not be made.

**What a wait holds.** Nothing of a transaction, which has been discarded, and nothing of a task scope, which has settled. The slot of the
session. And borrows in one case: a handler that was to answer an offer of a parallel operation fails, while the invocations keep what
they were lent. `RuntimeDiagnostics leasesIssued`, a count of what the process has lent, tells it. What an invocation lends on lies within
its own lease and is not counted. This needed a primitive, since the lease records name the holder and not the issuer.

**The page.** With the workspace's box "Wait at errors", one for each tab and off by default, `eval.evaluate` carries
`waitAtError`. For whoever asked nothing has come back at a wait: `MtClient` keeps the promise of the request open over every
wait and settles it with the evaluation's end, so that Do it, Print it and Inspect it do with that end what they always do. The
client keeps the wait (`client.waiting`), sends the choice (`choose`) and counts the time down on its own clock, without a
request. `badRequest` and `evaluationNotWaiting` refuse a choice; every other reply is the evaluation's. After a reload, or when
another tab gives the session back, `session.attached` tells of the wait and of the evaluation's `purpose`. Without a connection
the page shows no time: the image waits `graceMillis` for it and no longer, and then the page ends the wait as the image has
done, so that it does not stay closed where the image is gone. A choice that was under way as the connection closed is no wait
any more; what it led to comes with the next connection. The end of a wait never puts the focus into the editor, where the
evaluated text is still selected and the next key would replace it: it goes to the status line, once the end is shown there, so
that a screen reader reads it once; and the editor's selection is reduced to its end. A field stands before its button, so that
Tab leads from a value to what sends it. What a refused entry was is said in the page's own words, since the image's text names
handles. Of several restarts with one name only the innermost has a button, since a name chooses that one. The Browser's own
evaluations do not ask for a wait: the question has one place, and a notice over the title of every other view leads there. The
notice takes no room of its own, and the editor has a fixed height during a wait: what comes and goes, a wait, a refusal or an
end, moves nothing that lies above it.

**Bounds.** One wait a session, 20 in one evaluation, 32 restarts, 64 frames; 600 seconds, the global `EvaluationWaitSeconds` from
1 to 86,400. The global is bound to 600 in the image, so that a person finds it and reads it: the package's manifest declares it,
and `EvaluationWait class >> initialize` assigns it in the boot phase. `Smalltalk at:put:` there would be a change of code, which
advances the epoch and makes two builds differ. Like every global it is sealed then (ADR-014): `Smalltalk at:put:` binds another
value, and an assignment is an `ImmutableError`. A page that does not come back ends the wait with the grace period of 60 seconds,
so a forgotten one holds nothing for longer, whatever the limit.

**The journal** has a line of kind `choice` for each choice that is taken, written before the evaluation goes on. A version before this
one ends its reading of a journal at such a line, as at every kind that it doesn't know.

**Tests.** `EvaluationWaitTest`: each choice, the choices that don't fit or come too late, each pair of ends in both orders at the
cells, and in the session as the table says, the choice and the time at about one moment, a cancel in a cleanup block, two waits in one
evaluation, the transaction's two sides, and the replies without `waitAtError`. `ExceptionProtocolTest` has `sendAgain`;
`McpEndpointTest` a workspace's session, which waits for events; `McpJournalTest` and the reader's unit test the line.
`tools/browser_check.py --wait` has the page.

### The second slice: an agent answers

*Over MCP: the endpoint, the supervisor's part, the plugin's guide.*

**The tools.** `evaluate { …, waitAtError? }` passes the wish on to the workspace's session. A reply with `waiting` is a
result, not a tool error: nothing has failed yet, and Claude Code shows an error's text cut. `answer_evaluation { workspace,
number, choice, restart?, sources?, handles?, timeoutSeconds? }` is `eval.choose` in the same session, a call of the
kind `#choose`, and is answered by the code that answers `evaluate`. The toolset stays 2: an optional argument and a tool
added (E.10). `number` is required although a workspace has one wait at most: an answer decided on for one error must not
reach the next.

**The session says what waits, the endpoint words it.** Every error that the session answers while an evaluation waits
carries `waiting`, with the seconds left then. `textOfError:` writes the choices from it, a line each. So `evaluationWaiting`, a
choice that does not fit and an answer to an old number all tell an agent that has lost its context how to go on. A
report of a restart is cut at 120 characters in the text, so that 32 of them stay whole in Claude Code (E.6);
`structuredContent` has it all. The endpoint keeps what it was told last (`McpWorkspace >> noteWaiting:`) for `image_info`, and
the end that no call was open for, from the session's `eval.completed`: an answer that comes too late is told how that evaluation
ended (`ended`), as soon as it has. A wait is shown only while an answer can be given: not while one runs, and not once the time
is up, though a cleanup may still run. The number stays until the end is told, so that the end is never taken for another wait's.

**What a waiting workspace answers.**

| Call | Answer |
|---|---|
| `evaluate`, `inspect`, `release`, `run_tests`, the view `regions` | `evaluationWaiting`, with the choices |
| `answer_evaluation` that does not fit | `badRequest`, with the choices; the evaluation waits |
| `answer_evaluation` under another number | `evaluationNotWaiting`, with what waits |
| browsing, the code tools, the other views, `checkpoint`, every other workspace | as always. A unit may close while an evaluation waits; the evaluation's entry lies in the unit in which it ends |
| `image_info` | `evaluating` true and `waiting`, without the stack |
| `close_workspace` | closes at once, ends the wait and names the process |
| an hour without a call; a ninth `open_workspace` | the workspace is busy, neither closed nor taken |
| the end of a client's session or connection | nothing ends: the workspace is named by its handle (C.4), and any client answers |
| the end of the input, a stop of the server | ends the wait, as every evaluation; also in a cleanup block |

**What a cancel ends.** A cancel is a client's `notifications/cancelled`, a closed stream or a call's limit. It ends what the
call runs, and an evaluation that waits is run by no call.

| The cancel | The evaluation | The call |
|---|---|---|
| of an `evaluate` or `answer_evaluation` that has answered `waiting` | waits on: the endpoint knows no such call any more | was answered |
| of one whose session has told of the wait, the endpoint not having read it | ends. Nobody has learned of the wait | nothing for the client's cancel, `timeout` at the limit; never `waiting` |
| of a later call in the workspace, such as an `inspect` that is being refused | waits on | as always |
| of an `answer_evaluation` still queued, or not yet read by the session | waits on | nothing; at the limit `timeout`, which says that the evaluation still waits |
| of an `answer_evaluation` whose choice was refused, the endpoint not having read it | waits on | nothing, or the refusal |
| of an `answer_evaluation` whose choice has been put | ends, or has come to its end | as `evaluate`'s |
| `cancel_evaluation`, **Cancel…** in a tab, `close_workspace` | ends | an open one: `evaluationCancelled`, `closed` |

For the second row the endpoint drops the `waiting` it reads for a call that is being cancelled (`McpCall >> awaitEnd`) and takes
the evaluation's `eval.completed` as the call's reply, so that one call at a time stays true until the turn has ended. For the
third to fifth the cancel names the first and the last request of its call (`SessionRequest cancelEvaluation:from:through:`), and the
session spares an evaluation whose wait it told of before the first. Until then a cancel was for every request up to the last, on
the ground that all earlier ones had been answered; one that waits has not.

**The gate** (K.4) holds `answer_evaluation` as it holds `evaluate`, since the evaluation runs code; `giveUp` passes, since a call that
only ends something must not wait for reading. The refusal says that the evaluation still waits. The time runs on meanwhile.

**A wait that is over holds nothing.** `ToolSession >> isWaitingForChoice` asks the cells. Until this slice a session whose
evaluation had given up at the end of its time, and stood in a cleanup block that did not end, refused everything with
`evaluationWaiting` until the cleanup ended, and only `cancel_evaluation` reached the turn. Now the next request goes behind it, its limit
cancels the turn, and the answer is `evaluatorBusy` with the process (E.4).

**The supervisor.** `answer_evaluation` has the deadline of `evaluate`: its `timeoutSeconds` and `margin`. Between the reply that
an evaluation waits and the answer no request is in flight, so a wait of any length asks nothing of the watchdog. After a
crash the workspaces are closed, and the wait with them.

**The limit is a person's.** `EvaluationWaitSeconds` is bound by the image's build, so for a workspace's evaluation it is the image's own
code, and setting it is a `CodeChangeConflict` (D143). A tab's evaluation may set it. The guide says so.

**The journal** gets its `choice` line from the evaluator, on disk before the reply. While an evaluation waits, its source is in no line
yet, as while one runs: a crash loses it.

**The guide.** `workflow/references/waiting.md`: when to ask and when not, the loop, the choices, what the wait holds, what ends it, the
user at the browser. Its examples are sessions of tool calls, a new kind that `tools/plugin_check.py` runs over a copy of
`examples/shapes`.

**Tests.** `McpEndpointTest`, "waiting evaluations": each choice, the reply field by field, replies without `waitAtError`, what else a
workspace answers, the gate, two answers, a late one, every row of the cancels, the limit, the close, the journal.
`EvaluationWaitTest`: the cancel by first and last request, a time that is up before a long cleanup. `tests/mcp.rs`: the loop in a
project, each choice, the journal's file, the end of the input, under both executors. `tests/serve.rs`: the client goes away and
another answers, two clients at once, an event stream, the stop. `supervisor.rs`: the deadline.

## Note (2027-01-01): what a person reads of an agent's workspace

*(K.3, K.4, K.7.)* The handle of a workspace was made for calls, and a person met it in the Changes view, as `workspace w07a…`, beside
`session 5 [mcp] w1` in the Processes view and `workspace 5` in the dialog. The number is its name for people now, in every view: the listener
keeps the numbers of the workspaces that the endpoint announces, closed ones too, and answers them to a tab (`server.workspaces`). Records and the
journal keep the handle. The dialog tells the time of the other writer's change as a span, for the image knows no time zone; texts that
an agent reads keep UTC. The process that writes a project goes on describing itself for both readers, and the page has words of its own
for each of these descriptions (`writerInWords`), which a test holds against the command's source.

## Note (2027-01-01): the guide divided, and what the check holds of it

*(G item 6, H.5; D264, D268.)* The guide is a page with six below it, `docs/use/claude-code/`, for people; its sections 13 and 14, the plugin's parts
and what was read in Claude Code's documentation are `docs/maintain/claude-code-plugin.md`; part 10 of the architecture took the journal's files,
who is one writer and what registers. The notes above name the old sections by their numbers.

The one generated table became a page, `tools.md`. `tools/plugin_check.py` writes each tool's hints and arguments into it from the image, under a
heading that a person has written with what the tool is for and what it answers. The descriptions that the image gives an agent are not
repeated there: they are instructions, and stand in the skill's reference. New is that the page's table of errors is compared with the tags
that the endpoint's sources send, both ways, and the list of tools to allow with the read-only hints.

One statement of the guide did not hold and is corrected: attached, a restart of the server after a checkout does not recover "the same
way". After a clean stop the image is built from the files, and nothing is offered. Two were incomplete. A class that was removed is defined again
on the base that `describe_class` answers for the removed one, and `absent` is refused as `stale`. And a grant may end earlier than an hour
after the last use of a workspace, because a ninth workspace closes the idle one that was used longest ago.

## Note (2027-01-01): a clean stop offers nothing, and two replies mended

*(J.3, J.4, J.7.)* The command `/manytalk:rewind-image` said that a restart of an attached server recovers its files the same way. It does after a
crash. Whether a clean stop ought to offer as well was looked at again, and it stays as built ("a clean stop ends it", the notes of WS-RJ1): what the
tools changed is in the files, and what the files lack at that moment is what somebody took back with git, or what an evaluation installed, of which
the replies had warned. To offer that at the next start would ask about yesterday's rejected changes each time. The lines stay in
`build/journal/previous/1` for whoever wants one back. The command and the refusal of `rewind_image` say so.

`adopt_changes` compared the files before it took them in, as every call does, and reported that state after it; it compares again now.
`cancel_evaluation` of a number that runs no evaluation answered over stdio that the session had no listener; it is `notFound` in the same words over
both carriers, with the view that lists those that run.

## Note (2027-01-01): the services know who sends

*(K.3, K.4 item 6; ADR-017's note of the same day.)* `PackageManager request: #apply:… withArguments:`, and the same through `PackageManager service`, reached
the one writer past every check that `PackageManager apply:` makes in an evaluation: it replaced the user's method, took values from objects, removed
the class, and could sign as a tab. The checks are in the turns now, which are told by the runtime who sent the message:

| Service | From an evaluation or a test run of a workspace |
|---|---|
| `PackageManager` | the form that names a writer, files or a tool is refused. The other is signed with the evaluation's writer and workspace, whatever it says, and refused where it replaces another writer's code or takes values (`applyForEvaluation:`). `apply:` signals the refusal as `CodeChangeConflict`, as before |
| `SystemChangeNotifier` | a record that `notify:` did not hand over is dropped, and nobody hears of it; who wrote what before a start, whose workspace is whose and which packages are the application's is not taken (`hostProtocol`), nor a registration or its end in the name of another session |
| `McpJournal`, the recorder | takes what an evaluation says of itself (`evaluationKinds`), never a change of code: the next start goes by these lines. `ChangeJournal install:` and `uninstall` are refused |
| `HttpServer` | nothing that asks for an approval or answers one (`approvalsProtocol`) |

Queries stay open to everybody. A tab's evaluation is the user's own and is not held to this, nor is a program. The sources writer and the
listener have no name by which an evaluation could reach them; a `ToolSession` made in an evaluation sends as the evaluation.

What this is not: a wall. An evaluation runs in the image, with the image's reflection, and can reach the system's own objects. It closes the doors
that stand open by name, so that nobody goes through one unawares: the questions protect against mistakes, not against intent.

*Amended the same day, after the review.* The notifier took a record that an evaluation had made itself, signed it with the evaluation's writer, and
kept the user as the method's. But it went out to the endpoint, which notes writers on its own: it took Claude for the last one, and four tools asked
nobody. Now `notify:` binds `ChangeJournal announcement` while it sends, and the runtime tells the service so with the message, as it tells the writer.
Nobody else can bind it in an evaluation (`ChangeJournalBinding >> trueDuring:`), and what comes without it is dropped in the turn. And the endpoint takes an
evaluation for a target's last writer only where the notifier does (`keysOf:writtenBy:`).

Tests: `McpEndpointTest >> testNoWayToTheServicesIsUnchecked` and `testNobodyHearsOfAChangeThatAnEvaluationOnlyClaims`, the journal's
`an_evaluation_writes_no_line_that_says_who_changed_what`.

## Note (2027-01-01): a rewind over the changes of others asks

*(J.7, K.4 item 6.)* `rewind_image` took back whatever had changed since the unit, in the files that ManyTalk wrote and in the image, and asked nobody. What was
saved is offered for replay, so it was thought harmless. But a user who saves a method in a tab, and finds it gone, doesn't look for an offer that
Claude got. So it asks as a write does, where somebody else has changed code since: a tab, its evaluations, another session before a restart
(`approvesRewind:unit:`, `othersSinceUnit:force:`, kind `#rewind`). A unit remembers the number of the last change when it closed; an entry of the
journal from before a restart is compared by its time. The yes is bound to the unit and to the changes that the dialog named.

- **The client's own changes ask nothing.** Over standard input and output there is one client, and every workspace of this image is its own.
- **What came from a file on disk** stays in the file and asks nothing, but with `force`, which restores hand edits too.
- **`force` answers for nobody who can be asked.** It is there for an image that is broken; where the client shows no dialog and no tab
  is open, it goes on as before. Without it such a client is refused `approvalUnavailable`, or the question waits for a page where one is served.
- **The dialog counts the objects** of the project's classes (`PackageManager objectsOfPackages:`, the walk of a layout change's dry run).

*Amended the same day, after the review.* Objects alone asked nothing. But data that the user made in a tab's evaluation is theirs as much as a method,
and nothing offers it again. So the rewind asks too where a tab has evaluated anything in this image, a test run included: in the whole image, not only
since the unit, for the image is built from files and holds no object of before either, and what a tab started may still run. Nobody can say
which object is whose, so the dialog says it of all of them: how often code was run in the browser, when first and last, and that everything that it
made in memory is gone. The listener counts an evaluation as it begins (`ApprovalBoard >> noteActivity:`), and the yes is bound to the number. An
image that was built anew starts at none.

A third reason is an application that the image serves, whoever started it: whoever uses it in a browser has no session here, and nobody counts what they
enter. So the rewind asks while a program has a listener open, and names the port and since when (`NetListener openPorts`; the primitive `netLocalPort` with
nil answers for all of them). The browser tools' own port is left out. The yes is bound to the listeners.

Whether a page is open is asked now, not assumed from the listener: a session whose connection ended takes its approvals' queue back
(`ToolSession >> detach`), and a page subscribes as it connects. So `force` goes on where the page is served and nobody has it open.

## Note (2027-01-01): an approval for the values of objects

*(K.4 item 6, K.8; D274.)* The approval asked about code alone: a write over another writer's version. A class's header that leaves a variable out takes
values from objects, and the objects are nobody's version of anything. So that is a reason of its own to ask, whoever wrote the class: the kind
`#values`, or a part of the approval of a write where that is asked for anyway. Its targets name the variable and the number of objects that
have a value, as the image counts them. The yes is good for so many, and the grant (D145) for none. The call's `removed` is what the model says it
knows, and is only compared before anybody is asked; what the change is made with is the yes. A replay asks nobody and is refused where objects
of now have values; its sentence names `define_class`, with all that the call needs (`textOfReplayedLosses:error:`). An evaluation can ask nobody, so its
`ClassUpdate` takes no values, whatever it says in `removed`, and a test run's neither: a test that wants to see values go runs in `manytalk test`. The
system's own `Behavior primReshape:` refuses an evaluation the same, whatever its `#agreed` says: where a variable goes, it has the event count first
(`lossesOfEvaluationIn:`). Details: ADR-021, "the tools say what happens".

## Note (2027-01-01): the category names the directory's package

*(B.3, B.5.)* B.5 has it that a method belongs to the kernel unless it is filed under an extension category of an application's package. The image
holds no other trace of the directory a method came from, and the builder took any category: what an application had filed under `accessing` or
`*Kernel-Objects-shop` was the kernel's from then on, for the browser, an export and the tools. So the boot plan refuses it (`BootErrorKind::Category`).
In the directory of P a method on a class of another package stands in `*P` or `*P-protocol`, and a star on a method of P's own class names P as
well, as a class moved into P from the package that P extended has it. A slot for the package in the method object was the other way; it would have needed a new layout for what
Tonel's convention says already, and a file could still have said one thing and the image another.

What a category names is the longest name of a package that there is, capitals counting. One function in the builder decides it and one in the image,
where five places had each its own. Two of them took a prefix for the name: the export and the writer's files, and the tests that `--project` chooses.
The interpreter's `is_kernel_code`, which chooses the frames of a report, still knows the kernel's packages by how their names begin.

*Amended the same day, after the review.* A method enters a running image by several doors, and the rule holds at each, for where it did not the method
got into no file and was gone after a restart. `PackageManager` refuses a star that names no package for a method saved by itself, for those that
come with a class, a new version or other variables, and so for an evaluation's `apply:` and the journal's replay. Under a project the session
refuses the kernel's star on a method that comes with a class. Taking in a file has the builder's rule and sentence, for a method that comes along with a
header too. An evaluation that installs a method itself is not asked: it writes no file, and says so. Last, the sources' writer warns of every
method of the class it writes that no file holds, so that a door which nobody has thought of loses nothing in silence.

A package defined later changes what a category names: `*Shop-Core-accessing` is Shop's until there is a Shop-Core. To move the methods at that moment takes
three writes, and a crash between them leaves a method in two files or in none; so the new package is refused, with the category to save
each method in first. The removal of a package is refused while it has methods on other packages' classes. They stand in the folder that is deleted
by hand afterwards. Both walk over the image's methods once, 15,000 in some 30 ms, the first only where a package has the beginning of the new name.

The image writes a package into the folder of its name, and a build passes over a folder without a `package.st`. So whoever writes the project does not start
where a folder has another name than its package, and an evaluation's package gets its `package.st` with its first file.

`adopt_changes` asks the user what `code.loadFromDisk` with `check` says can come in. The yes is bound to that too: if something that was said to stay
out can come in by then, the question is asked again.

*Amended the same day, after the second review.* A method that changes its file is written into the new one before it is taken out of the old one
(`SourcesWriter >> sync:packages:only:header:`). Before, a failed write or an end of the process between the two left it in none. Now an end leaves it in
both, and the two differ in the category alone, which doesn't tell which one was meant. So the builder names both places and leaves the choice to the user. With a
journal the recovery puts the files back to the unit. For that the host notes every write before it begins (`build/journal/writes`): the journal names
a file only after the whole change, and what was written just before the end passed for a hand edit, and was kept. The note is not synced to the device; it holds
for a process that ends, not for a machine that does.

What could not be written is owed (`owed`, `owedPackages`), in the writer's memory: each later save tries all of it again, or says it again. Until then that was so for
a variable's new name alone.

The folder's name is asked for only where the package's name is one that the host writes: nothing of a package `Läden` is written, whatever its folder is called, and how a
file system spells the letter is no matter then. `PackageManager` refuses to define such a package. To write it, the host's rule for folders (`mt_net::sources::is_package_name`)
would have to take any letter, compare names in one normal form, since a Mac hands out a letter and its mark apart, and keep Windows' names out.

*Amended the same day, after the third review (J.4, J.5).* The recovery decided for each file by itself, and a person's file stayed while its partner was put back: a
method that had moved was then in both files or in none. The files of one change belong together, and those of one class (`Journal::hands`): if one is somebody's, all stay, across
changes that share a file. A change is known by its `filesWritten` line, and the interrupted one, which has none, by the notes of the writes begun. The class counts because the line
names only what was written: where the method could not be taken out of its old file, the warning tells the person to delete it there. What stays is offered all the
same, marked `filesStayed`, since a part of the change may have got into no file. The start's line says all this, with a few names and no control characters, for they come from a
file that anybody may have written.

Known, and left so: after an end between the two writes, a person who takes the method out of the old file by hand, with exactly the bytes that the image had meant to
write, finds both files put back. The time of a file could tell the two apart, and was refused as a rule: a clock that is set, a network drive, a synchronised
folder, an unpacked archive and a checkout all change it, and it would decide over somebody's text. The start's line names the interrupted change, and says to take a method out in the
image.

What is owed is tried once more at a clean stop and at a `checkpoint`, whose snapshot is of the files, and named there and in `image_info` (`writesOwed`). The stop's word goes to standard error;
where the page stops the server, `server.stop` answers it. An evaluation's class without a file is written before its subclass's file and before an extension of it, as a required
package is. A class whose file somebody deleted is told from it by the host's base of the file, and stays deleted.

What is owed is added to and never replaced (`SourcesWriter >> owe:in:of:`), and is owed before the first write rather than after the last. A file that is written twice for a
move gets all that it lacks both times. Before, the second time replaced what the first had found missing: of two methods one was forgotten, and the stop said that all was well.

## Note (2027-01-02): many contents, one forced write

*(J.3.)* The first start of a project with 20,000 source files answered nothing for 112 s on a Mac. The snapshot copied each file into the store and forced each
copy to the device, 4 to 5 ms each (`F_FULLFSYNC`, which Rust's `sync_all` is there). The promise behind it stays: what a manifest names is on the device before the manifest is.
It asks for one barrier, and not for one a file.

**Chosen: one file.** All contents that the store lacks go into a pack (`store/pack-<hash>`), which is written, forced and renamed as each file was, and its directory forced after it. A single
new content, which is what nearly every save makes, keeps its file. 20,000 files: 3.9 s until the first answer, the build and the reading of the files included; the second start 3.7 s.

*The other ways.* A plain `fsync` for each file and one `F_FULLFSYNC` costs 0.12 ms a file on macOS, as little as making the file, and would do there. Linux has `syncfs`, which waits for what every other program
writes too and did not report a failed write before 5.8; for Windows there is only a call of the native interface (`NtFlushBuffersFileEx`), and making 20,000 files is what costs there. Several threads divide the time and keep
the number. To force nothing, as the source file is on the disk anyway, would be a weaker promise: the file is replaced by the next save, and by then the copy has to hold.

**What counts as held.** A name proved it until now: a file with the right name was taken for the content, torn or not. Now a content counts once it was read and has its hash, asked once for each
content and process; a pack is read whole for that, 20 MB in about a tenth of a second. Each content of a pack counts by itself, so a tear costs what lies behind it and a changed byte one content. What doesn't
count is stored anew by the next snapshot that needs it, and a rewind that needs it says that the copy does not match, as before.

**Collection.** At a start a pack goes when no kept manifest and no recovery names anything in it. If a part is named, the part is written into a new pack, and the old one is removed after that is on the device. So
the store has what is named and nothing else, as it was with files; J.8's promise on what stays of old texts doesn't change. If the new pack can't be written the old one stays. What an interrupted write
left (`.<name>.writing-…`) is removed there too.

**Going back to 0.11.2.** Its store is read as it is. The other way, 0.11.2 passes over a pack, neither reads nor removes it, and stores every file anew at its first start, as slowly as ever. After a clean stop that is all. After a
crash it can restore nothing that is in a pack, and restores the rest: of a method that was moved since the last unit one file goes back and the other doesn't, so that it may be in no file and only be offered. So: stop the server cleanly, then go back; or start this version once more after the crash, and stop it.

*Amended the same day, after the review.* **What can't be read is never removed.** A pack without permission, or on a disk that fails, was taken for an empty one, and the collection removed it with all that was named
in it. Now it stays, with every start naming it on standard error and in the recovery's report (`told`), and the store goes on with what it has; the same for a pack whose end can't be read, for one with a first line that this
version doesn't know, and for a directory that can't be listed. A torn or changed pack stays as long as anything is missing that a kept unit names: it may be in there.

**A unit is put back whole or not at all.** Where the store lacks what one of its files had, none goes back: with one of two files a method that had moved between them would be in both or in none. The files stay as they are,
which is as the image wrote them, and the changes are offered with `filesStayed`. Standard error names what could not be put back and why, which only the report's `failed` did.

**A start that ended before its first unit pushes no session out.** Such a session has a journal without a unit, or only the writers it took over, and no manifest in `units/`. A journal without a unit beside manifests was
cut to nothing, as a power cut may leave it, and is kept. With one manifest it may as well be a start that ended between the manifest and its line: of those the last one is kept, in the place of the one before it. Five of them, as from a start that is killed again and again, had replaced every kept
session. Nothing of one is kept now.

*And after its second look.* **A write that fails in the middle** left a unit half put back, by the disk or a permission and not by the store. Every new content is written beside its file first now, where a full disk shows, and only then the names change
(`Journal::put_back`). What was there keeps a second name until the last file has its own, and takes its place again if one fails. Of a file that is written over the second name is made first, a hard link or a copy, so that it is never missing, not even
for a process that ends there: the next start would take it for removed by a person. Only if the taking back fails too is a part in between, and the start says which.

**Who edits a file meanwhile keeps the edit.** Between the recovery's reading and its last rename an edit had vanished without a trace. What the second name holds is compared with what was read, after the rename, since an editor that had the file open writes into that:
if it is another, all is taken back and the edit is in its file. One that comes later still, when all files have their names, is kept beside its file as `<file>.edited-1`, which no build reads, and the start names it. What remains is an editor that puts a
file of its own in place in the moment between the second name and the rename, as K.7 has it. A process that ends within those steps leaves second names, `.<file>.before-<pid>-<n>`, which no cleaning of half-written files takes: the next start clears
one whose content is in the store or in the file itself, and keeps any other as `<file>.edited-1`. A file that is locked, by the system or by another program on Windows, gets no second name that would stay.

**Where it isn't known what is named, nothing is removed.** A kept session's `units/`, one of its manifests or its journal that couldn't be read at one start was passed over, and what only it named was collected. Now that start removes nothing from the
store and names the file. A torn pack that stays is named as well.

The collection walks the store once, and not once for each pack that it drops. What a large project costs in memory is noted and left: with 1.6 GB of sources the process had held 1.7 GB, of which it used 130 MB afterwards.

The tests count forced writes and files read (`a_snapshot_forces_a_few_writes_however_many_files_there_are`), and cut and change a pack at every byte.

## Note (2027-01-02): what a save costs in a large project

*(K.7, K.8; ADR-022 J row 7.)* With 20,000 classes in 200 packages a save took 245 ms, and 30 to 85 ms of that had come with the longest name of a package. What went over all packages or all classes for each save, or for each element
of something, and how it is asked now:

- The names of all packages, sorted for every request, 10 ms, and several times a save: kept sorted until a package comes or goes. Which package a category names is a request of its own
  (`PackageManager packageOfCategory:`, `packagesOfCategories:`), and not a look through the names.
- Whether a new package takes methods from another one: an index of the extension categories of each class (`starred`), which is kept with the index of selectors. Before, a walk over all methods, 0.6 s.
- The index of selectors itself: a copy of the selector's list for each class that has it, which is the square of them. 20,000 classes with the same five selectors took more than 150 s. The lists grow now, and are
  copied once at the end.
- The paths of a class in each package's directory, looked through as a list for each of them; and on a file system that ignores case, all bases looked through for each path that has none: a set, and the paths by their lower case.

`tests/scale.rs` counts the steps of the first four in a small project and in one four times as large. What stays is the walk over the files before each call (K.8, J.7).

**One walk for each call.** That was two: the poll for what changed on disk and the comparison with the unit each went over all files, 45 ms each on macOS and 300 on Windows with 20,000 of them. The poll's answer has the number of its walk now (`walk`), and the
call gives it to the comparison (`SystemJournal compareByWalk:`), which takes that walk once, if no later poll has replaced it and the process has begun or ended no write since. Any other comparison makes its own: before a unit closes, and when an approval
has been given, which may be minutes after the poll. So no answer is older than its call. Turned down: a walk that is good for some time, which would miss an edit made right before a call; and a watcher of the file system, which each system has in another form
and which may drop what it saw.

A walk reads size and time with the name where the directory has them, as Windows gives them, and goes over the directories with up to four threads (`crates/manytalk/src/sources/walk.rs`, with what that means for a file with two names). With 20,000 classes on macOS, beside other
work, a save takes 66 ms in place of 184, and a call that only reads 41 in place of 112. `a_call_goes_over_the_source_files_once` counts the walks of a real server, for an evaluation, a reading and a save: one each.

## Note (2027-01-02): a tool call that takes long

The watchdog (J.6) asks an overdue endpoint by a ping, which the endpoint was to answer whatever a call waits for. It
did while a workspace evaluated. It didn't during the work of its own session, which ran inside the endpoint's process
in one step: a browsing call, a save, an adoption. With 20,000 classes an adoption of 2,000 files took minutes, and so
did the first question for the senders of a selector that many classes define. After 30 s without an answer and 30 s
without a pong the parent restarted the image, and every workspace was gone. The causes of the long times are mended
where they are. But any call may take minutes one day, and what is at work isn't hung.

**The work beside the loop.** 
- What the endpoint's own session does for a call runs in a `Task`, in a session made for it, and answers its text
  (`McpWork class >> answer:…`). So does each question to the package manager; what the sources writer is asked is a
  request already. The handler waits for it where it stands (`McpEndpoint >> await:ending:steps:mayEnd:`), and after a
  quarter of a second it begins to serve meanwhile (`serveBeside`). Nearly every call is shorter, and for it nothing
  has changed.
- Served are a ping, a cancel, the opening of a session and the lists. Beside a call that only reads also `evaluate`,
  `answer_evaluation`, `run_tests`, `inspect` and `release`. Beside a call that writes code, or a unit's snapshot,
  only what an evaluation has that runs already: its reply, its limit, its cancel and `answer_evaluation`. One that
  began then would see half of an adoption.
- Everything else waits and is taken in its order before the next message: what reads or changes code, and a
  workspace's later call behind its earlier one. So an adoption is one step for every MCP call, as it was. For a
  browser's tab it is as many steps as before.
- The gate (K.4) is passed over nowhere. A workspace with notices that it hasn't been told waits with its `evaluate`
  too, and a reply sent beside a work heads none: they come with the next. An evaluation that has changed code itself
  is answered after the work, since a reply waits until the journal has its changes (J.3), and the journal's entries
  are made then.
- No handler is entered beside itself. What is served beside a work asks for no code and waits for nobody;
  `testOnlyWhatNeedsItsWorkspaceIsServedBesideAWork` holds the list over the whole tool table.
- What a handler computes in the endpoint's own process is short, but for loops over all files of an adoption before it asks
  the user. They serve in between (`McpEndpoint >> breathe`).
- A unit of the journal can't hold half of an adoption through this: units close where no call is in flight (J.5), and
  the adoption is one.

**A cancel.** A read ends at once, its `Task` cancelled; the turn of a service that it waited for goes on to its end.
A write goes on too, and an adoption from the moment on that it takes files in: half an adoption is worse than a wait.
Its reply is dropped, as ever, and the next reply says that it was completed (`completedAfterCancel`), as the
Transcript does. Before that moment nothing is taken in. What a call reads after its write is done, such as the new base, it
reads to the end too (`McpCall >> hasWritten`): a cancel there left the write unsaid.

**A change that is half made.** A reply beside a work flushes the notifier, and a test run may be changing code at that
moment. Its change had advanced the epoch and its record wasn't there, so the backstop (K.2) told a gap, and every
workspace's next write was held for it. Such a flush was rare before, and is common beside a work. Now every kernel
method that announces a change says before its first advance how many it may make, and after its record that it is done
(`SystemChangeNotifier class >> changing:during:`). A flush leaves what is under way for the next one. It counts to the
epoch that its sender read before it asked, since of each change up to there the service has heard by then. A change
that ends without a record is a gap at the next flush. Two limits: while changes are under way, as many silent ones may be
told a flush later. And an evaluation of a workspace can't say that a change is under way, for that would hide one.
Rejected: a flush that waits for the change, since a class's `initialize` may take as long as it likes in the middle of one.

**Progress.** With a progress token a call hears every five seconds how long it goes on, and an adoption how many of
its changes are in.

**What stands still.** Since a ping is answered beside a work, a work that waits for what never comes would be found
by nobody. So the endpoint looks every five seconds whether anything of the image but itself runs or could run
(`McpWork >> lookWithin:inAll:`). One that computes, a long operation, the host's work on files and a collection are
all at work in this sense. If nothing has moved for a minute (`still`), the endpoint keeps the pings, and the parent
restarts the image half a minute later, or a minute and a half where a deadline has just begun again. A work that goes
round in circles moves. It has `work` in all, half an hour, as the host's has. Until then it can be cancelled, and the
others are served. It hides where something else in the image computes all the time; then `work` finds it as well.

**What is as it was.** One operation of the machine that takes very long stops everything under the reference
executor, or with one worker, and the host's loop with it, which has ten seconds (`slice`). What the tests give as
sources writer or listener can't cross into another process; for those the work is done in the endpoint's.

Rejected: the watchdog's learning of progress alone, as for the host's work on files. It would have ended the
restarts, but a person who waits two minutes also wants to cancel, and others to go on.

Tests: `McpEndpointTest`, category *tests - work beside*; `SystemChangeNotifierTest >> testAFlushInsideAChangeTellsNoGap`,
`testAChangeThatEndsWithoutARecordIsAGap`, `testAnEvaluationHidesNoSilentChange`; in `tests/supervisor.rs`
`a_call_that_takes_long_is_no_hang_and_leaves_the_others_served`, the same over HTTP,
`an_adoption_cancelled_before_it_begins_takes_nothing_in` and `a_call_whose_work_stands_still_is_found`. `McpWork
class >> delay:millis:` makes the next work long, or lets it wait for ever.

## Note (2027-01-02): replies and notices in a large program

*(E.2, E.6, K.4, K.8.)* A survey with 20,000 classes, and with 5,000 in one package, found replies that no model reads: Claude Code puts a text
of more than 50,000 characters into a file.

**Lists come in pages, all of them.** `list_packages` and `list_classes` answered everything; 5,000 classes were 805,000 characters. They take `from` and `limit` now, as `implementors` has them, 100
rows if the call says nothing. Two optional arguments, so the toolset stays 2. In all five lists a page ends where the text would pass 45,000 characters, whatever `limit` says, and `next` says where to
go on (`McpEndpoint >> fitting:rows:`). The browser asks `code.packages` and `code.classes` without a page and gets everything, as before.

**What changed on disk is counted beyond fifty files.** `image_info` named each file and each change in it, 428,000 characters after a branch with 2,000 changed files. It names fifty files now with two
hundred changes, and has the number of files and changes of each package (`divergedByPackage`). The comparison with the unit, which every reply carries while the files differ, names fifty of each kind.

**An export that no reply holds is refused** (`tooLong`, above 190,000 characters) before it is sent, and says what to do: read the project's files, which have the same text, or ask for the classes one
by one. Turned down: pages of an export. The files are there, and Claude Code reads them by parts itself.

**Many files at once are one notice.** A poll compares sixteen files with the image, and each call delivered some fourteen notices. So a workspace that had read five packages got 22 refusals and 750,000 characters
before the question of `adopt_changes` was asked for 300 changed files. Now, where more than 30 files differ (`SourcesWriter class >> manyFiles`), a workspace gets one notice (`kind: disk`) with the number of files and the
packages, once the first change that concerns it is found. It covers all that differ at that moment, compared already or not. The writer numbers each difference and each return of a file, and a workspace has the number that it
was told last. So what changes later is news, the next sixteen files are none, and a file that comes back and differs again in the same way is news too. An undelivered notice gives way to one of the present state, as the
one of low space does.

- The gate is as it was: what the workspace read is stale, and it has to be told before it goes on. A write onto a file that differs is refused anyway (K.7), told or not. `adopt_changes` alone passes with notices of the
  disk, for it shows the same files to the user, who decides. Another writer's change holds it as ever.
- The registry puts no gap mark for a change that is one of many: a mark would say that another writer's change was missed, and would hold a call for each poll. Where the queue is full, the last of them waits for room.
- More than 30 changes that come in from the disk, by this workspace's own call or another's, are one notice as well (`takenIn`). It replaces what was still to be told of the same methods on disk.
- The browser's tabs hear of each change as before.

Turned down: a larger share of each reply for notices. The text would still be read by nobody.

**An adoption of thousands of files.** After a branch was switched, `adopt_changes` took 449 s for 2,000 files and 1,779 for 4,000. Now it takes 36 and 93, with 20,000 classes and one method changed in each file.

- The square came from the end of it. Each file was polled by itself once its changes were in, and each poll answered the list of all files that still differed, sorted. The writer settles a hundred files with one poll now
  (`SourcesWriter >> adoptedFiles:`). Each text is compared three times at most: for the question, for the check and after it came in.
- The user was asked about files that nobody had compared. A poll hands over sixteen texts, so in a workspace that had not called before, a yes to 300 files took in 96, and the rest "remained". Every file is compared
  before the question now (`compareNext:`), and one yes takes in all. What is compared is compared with the image as it is: the same file counts as not compared again once the image's code has changed.
- A file that the host doesn't hand over stays one that differs, and says so. It was taken for one with nothing left to take in.
- The methods of a load look for their class among the headers, and the headers for the methods that come along, by name and not by a walk over all. So do the endpoint's reasons for each target in the question.
- The change records of more than 1,024 files have no room in the endpoint's feed while it waits for the work. It takes them off meanwhile and handles them afterwards, in their order (`keepChanges`). Before, every workspace
  was told that changes could not be told. A workspace's own queue holds a hundred: the rest go into the one notice of what came in, as a number.
- Each change is applied by itself, as before. The package manager has nothing to do for the whole image in one of them any more since the indexes of 2 January.

**The question for many files.** The dialog named each file and each change in it, 222,000 characters for 2,000 files, and what is grave stood somewhere among them. Beyond 50 files or 200 changes it has three parts now
(`McpEndpoint >> messageOfAdopting:keep:check:out:`).

- First what nobody may miss, by name and with its file, whatever the number, in this order (`graveKinds`): classes that lose values which objects have, classes that go, classes that lose or rename a variable, changes that take the place of one made in the image,
  files that are written over, methods that go, and package records. A class that only gets a variable more loses nothing and stands among the others. The numbers by kind stand above them. Of more than 200 the first 200 are named, and the text says so.
- Then the others in the first 50 files as before, and for the rest the number of changes and files of each package, with the number of those that come in only if they compile.
- And where all of it can be read before one answers: the browser's **Load from disk…**, if there is one, and git. After a switch of branches `git status` shows nothing, so the text names `git diff @{-1}` too.

What only went to another file is no loss. The check says which targets these are (`moved`), and the dialog says that they stay in the image. It said "removed from the image" of every class whose file had gone to another package's folder. A method counts
as moved only where the other file's version is sure to come in. The methods that go with their class are a number in its line.

**What the review of these found.** With more than 30 changed files no workspace was told anything. The sources writer answered rows that could not cross to the endpoint's process, the error was caught, and the workspace went on with what it had read. The endpoint's
tests had asked the writer in one process.

- The tests of the endpoint and of the sessions ask a writer whose arguments and answers have to be able to cross (`SourcesWriterBeside`), and `many_files_changed_at_once_are_one_notice_and_come_in_on_one_yes` in `crates/manytalk/tests/mcp.rs` has the actor itself.
- Where the writer can't say which files changed, the notice says that, and the log does (`noticeOfUnknownFiles:`).
- A change that came in takes the place of an undelivered notice of the same on disk only if that notice is older. A newer one tells of another edit of the file, and was dropped with it.
- A file that was compared once and edited again is one that nobody has compared. Its older version was shown, and taken for the file's, until a poll had room for its text.
- A change that is cancelled between its word to the notifier and the next step takes that word back (`SystemChangeNotifier changing:during:`). Otherwise one silent change after it was told to nobody.

**What the endpoint doesn't know it doesn't say.** It asks actors, services and the host in some twenty places, and went on with nil or an empty list where one of them failed. All of these go through `McpEndpoint >> asking:do:ifFailed:` now, which writes a line to
the log, one until the answer is there again.

| Who doesn't answer | Before | Now |
|---|---|---|
| the code registry, for what a call read | the workspace was not registered, and never heard of a change | the reply says so (`notRegistered`), and the workspace's next step is held once |
| the package manager, for a package's record | the package counted as absent | the call fails as `unavailable`, and says why |
| the list of open ports, before a rewind | no application served, so nobody was asked | the user is asked, and reads that it isn't known |
| the host, which compares the files with the last snapshot | the files counted as matching | they count as changed: a call that writes code is refused, and no unit closes |
| the change journal, for its state | the intent to close the unit was spent | it stays for the next quiet point |
| the browser page, for a question to the user | the dialog said that it could be answered there | the dialog says that it can't, and why |

The others cost no more than the line in the log: the page's lists of workspaces and grants, the clients' names in the journal. A text that can't be read as JSON or Smalltalk is none of these: that is an answer.

**Classes whose file is gone, or in another folder.** Where a branch drops a package's classes or moves them, `adopt_changes` took 78 s for 300 classes that go and a minute for 150 that move. Now it takes 9 s for each, and the time grows with their number.

- Whether a file went elsewhere is asked once for all of them (`SourcesWriter >> classFilesOf:`), and no longer with a poll of every file for each. Looked at are the files that differ, those that a poll found like the image, and the one in the folder of the package that the class is in.
- A class that goes takes its methods along, in one change. They were removed one by one before it, and if it could not go, since a subclass stays, it stayed without them. Now it stays whole. Of two classes that both go the subclass goes first.
- The class was looked up with `Smalltalk classNamed:`, which finds a removed class for as long as an object of it lives. So its file counted as `remaining`, and each adoption asked for it again. The writer asks for the class that has the name (`boundClassNamed:`), here and in three more places.
- A class whose file moved goes to the package of the new folder (`ToolSession >> definition:of:in:`). Its header alone left it in the old package, and its next save wrote a second file into the folder that it had left. A package that the image doesn't know takes a start from the files, and the refusal says so.

**Headers, questions, cancels.** Three small ones of the same review.

- Two headers say the same whatever the order of the pairs in `#constraints`, `#escapeSchema` and `#exportProjection` (`ClassDefinition >> saysTheSameAs:`). `#tag` and `#package`, which other Smalltalks write and the image doesn't keep, are no difference, if `#package` names the folder's. A key that nobody knows stays one, since it may be misspelled.
- A method whose category the file has in quotes, as a Symbol or a String, is the image's (`SourcesWriter >> chunk:of:holds:`).
- A load with many questions about variables gets as many of them as the model sees of an error's text, and `questionsMore`. The next call, with these answered, gets the next ones. 66 of them were 63,000 characters, of which Claude Code keeps the first and the last 5,000.
- What is told of an adoption that was completed in spite of its cancel counts the files that its result has as a number.

**What the build reads is taken in.** The rule behind these: whatever file the build accepts, an adoption takes in completely, and nothing differs then. `whatever_the_build_reads_an_adoption_takes_in` (`tests/mcp.rs`) goes through the forms of headers, methods, extensions and package files, compares the image with one built from them, and saves into each class.

- The place of a file is a part of what it says. A class whose file is in another package's folder differs, though its text is as it was, and goes to that package (`SourcesWriter >> is:in:`). Before, `git mv` alone left it in the old one, and saves were refused with nothing to adopt.
- A `#package` that isn't the folder's says nothing to a build. The adoption takes the class into the folder's package, warns (`ToolSession >> wrongPackagesIn:taken:`), and the next save writes the right name, and nothing else, into the same header (`SourcesWriter >> bytes:inPackage:`).
- The dictionary before a method is read by the reader of class headers (`ClassDefinitionReader >> readCategory:`): without a category, with other keys, with strings as keys. What the build refuses there makes the file one that doesn't read. `{#category:#x}` is such a one, since a Symbol may contain a colon.
- A target that was applied is settled with the file's hash, in whatever form it is written. So a key that nobody knows differs until somebody has taken it in, and no longer.
- A file without a comment takes the class's comment away.
- Of a class with files in two folders nothing comes in: not the class, nor methods of either file, nor its extensions (`ToolSession >> textOfTwoFilesOf:in:`). The question says so with both paths. At first the class alone was refused, and the methods of the second file came in. Once one of the files is deleted, the next adoption makes the image equal to the other.
- Where a class goes with its file and a file that extends it is left, the question and the reply name that one (`extensionsLeftBy:in:`): no build takes the project with it.
- Where the writer fails when it is asked what is on disk or what moved, the load fails as `unavailable` and takes nothing in.

**What differs in form alone.** A comparison that finds in a file what the image has makes its bytes the base, and under the change journal what J.7 expects (`SourcesWriter >> adopt:hash:`). So nobody is asked, no save is refused, and units close over it. This replaces K.8's rule that such a file stays the journal's difference until `checkpoint { accept: true }`: with a checkout on Windows, where git may change the line ends of every file, that refused every save, and the refusal named `adopt_changes`, which found nothing.

- A poll compares the first few files. Before a call is refused, the files that it names are compared (`McpEndpoint >> compareWithImage:`), and before a unit closes all of them, until one is known to differ in what it says (`compareForms:`).
- Compared are also the file as it was and as it is: where both say the same, nothing has changed on disk, whatever the image has by now. So a change that is owed to a file isn't asked about, and a write that is refused since the file changed compares it, and writes where the form alone is another (`write:to:`).
- Line ends, CRLF or LF, are form in a method's source, in the comment of a class or a package, and between the chunks (`source:saysTheSameAs:`, `ClassDefinition class >> isComment:like:`). Within a string literal they are its value, and a build from that file has another one: such a method is a change, and is asked about.
- A save writes the line end of the file's first line (`lineEndOf:`, `text:withLineEnds:`), LF into a new file. Before, it wrote LF into a file with CRLF. A chunk that isn't saved stays as it is, so a file with both keeps both.
- What a save takes out of the file, since the image doesn't keep it, stands in its warnings: keys beside `#category`, the comment between them and the method, and the header's keys that the reader doesn't interpret.
- Another form is only said of a file that a build takes. The host reads each file whose texts it hands over in a poll with the build's own reader, its name and its header included (`mt_syntax::tonel::check_file`), and gives the reader's words along as `problem`. Such a file differs as a whole (`SourcesWriter >> take:epoch:`), whatever of it the image has: a method twice, a comment left open at the end, an extension file that names another class. The image's own cut of a file passes these, and with them a unit closed over a file from which no start came.
- Nothing of it comes in, where up to 0.11 the other methods of a file came in beside one that doesn't parse. So the words have the path, the line, the reader's reason, and that the rest of the file waits (`McpEndpoint >> textOfUnread:`, `ToolSession >> adoptTarget:path:headers:`, and the refusal of a save).

## Note (2027-01-02): the stop begins when what was taken is done

*(C.3, J.6.)* The host began to count the 5 s for the stop, and told the supervisor the phase `stopping`, when the input had ended and its queue was empty. While a line was worked through before
the next was taken, that left the last call alone in the 5 s, and one that took longer was cut off without a word. Since a call that takes long is served beside (the note above), the endpoint takes all that waits, the end of the
input too, after 250 ms. Then the 5 s began with everything put aside: of 595 saves that a script had piped in, 400 were lost on a slow machine, because one of them had taken longer than a quarter of a second.

- **The image says what it has in hand.** `stdioWriteLine` with an Integer is no message but the number of lines taken and not done: one from the moment a line is taken, those put aside with it, none before the stop. `Inbox::ended`
  asks for it, and so the phase and the 5 s follow. No primitive more.
- **The guards stay.** A work that stands still (`still`) counts as none after the end of the input, for the supervisor asks by no ping then. An endpoint that says nothing for 60 s, which it does every 200 ms while it waits, counts
  as stuck. A signal and an output that is gone end the input at once, as before.
- **Nothing is cut off without a word.** When the image has ended, the supervisor answers each request that got no answer, a `tools/call` with the tag `stopped`, and standard error names the first ten. What the image had not been
  handed, such as the lines behind a signal, was not begun, and the answer says so. Of the rest nobody knows how far it came, for a write may be done and its answer not out: the words ask to look, and not to make the call again.
- A rewind as the last line is done on the files when the input has ended. The next image is started all the same, and answers it (`Inbox::owes` from the host, until the image speaks).
- An evaluation that was given up and runs on for ever in a cleanup is no sign that a work moves, once the input has ended (`McpWork >> ignore:`). Evaluations that are still open are: the image waits for them anyway, at most as
  long as their limits.
- **An image whose supervisor is gone ends at once, after the end of the input too.** The end of its pipe meant that, but only until the word `stop` had come: after it the end was taken for the ordinary one. So an image
  whose supervisor was killed in that time went on, and the project's lock, the supervisor's, was free. Since J.6 the 5 s bounded that, and the first answer that nobody took. Since the stop begins when everything is
  done, it lasted as long as the call under way. Now the supervisor keeps the pipe open until the image has ended, but for a signal's stop, which has 350 ms. So its end has one meaning (`demultiplex`). The image ends some
  milliseconds after the supervisor. For those the lock is free and a write under way can still come to its end. A lock of the image's own would close that too, and isn't built.
- **An evaluation or a test run from before the end of the input goes to its end too**, within its own limit, and so does one that waits for it in the workspace (`McpEndpoint >> finishCalls`). Until then a stop answered them
  `closed`, and a script that piped one in and closed the input got no result. One that waits at its error has answered its call already, and nobody can choose any more; nor can anybody give an approval. Nobody waits for those.
- **A signal after the end of the input ends evaluations, and no write.** An evaluation without an end had its whole limit otherwise, up to 1,500 s, for its collections counted as progress. What evaluates is answered `closed` at
  once, what comes later too. The saves and other writes go to their end under the rule of progress of WS-K63, and a second signal ends everything. The image hears of it where it says what it has in hand: the answer to `owes:` says
  how much of it may still be done (`Haste`).
- **A client that is gone without a signal counts as one.** While an evaluation runs nothing is written, so nothing met the closed output, and the next start had the project only to read. The supervisor asks the system each second after
  the end of the input (`mt_platform::reader_gone`, `poll`), which writes nothing. Windows has no such question for a pipe. There it sends MCP's `ping`, and the write fails.
- A signal before the end of the input ends all at once, as ever. So does Claude Code on macOS. On Windows it closes the input and ends the process tree 300 ms later: what runs at that moment is cut off with the image, and the next
  start recovers the session.

Turned down: that the host counts the answers by itself, for it reads no message; and an endpoint that leaves the end of the input, or the lines that it can't serve beside, in the host's queue. To know which lines it can serve it
has to read them, and the host would still not see the one under way.

**What a start would fail with is said before.** With a file that no build takes on disk, `rewind_image` ended the image, and no other could start. The refusal `filesChanged` even named it as the way on.

- The writer knows these files from its comparisons (`SourcesWriter >> refusedFiles`). `rewind_image` has all compared first, and is refused with the reader's words while there is one, for it keeps what somebody wrote into a file. With `force` it puts every file back, and goes on.
- `filesChanged` has the words and names no way that can't work. A unit doesn't close over such a file, and `checkpoint { accept: true }` is refused without a question, since no image could start from that unit.
- A child's `stopped` line has the error that its body ended with (`why`). The supervisor's answers have it, where the image did not start and where the restarting stops: until then they said that the standard error had it, which a client doesn't read.
- Not asked before a rewind is what only several files together decide, such as a class in two folders or a requirement that is missing, nor whether all methods compile. There the image ends still, and the answer has the error.
