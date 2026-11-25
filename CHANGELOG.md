# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on. Older entries are compressed as their releases age; each release's tag holds its
full entry, `git show vX.Y.Z:CHANGELOG.md`.

## [Unreleased]

### Security

- An evaluation can no longer use the web server's sockets (slice WS-MV3b, its review's M1).
  Socket handles were small numbers any process could use: an MCP workspace's evaluation took
  page requests from the listener, served its own script on the page's origin and wrote frames
  into a tab, and so could answer the user's approval in the page. The host now binds every handle
  to the process that opened or accepted it — an actor's turns as the actor — and refuses every
  other process's use before effect; a handle passes on only by a key its holder hands out (the
  new primitives `netHandOver` and `netClaim`), which the listener, its connection tasks and the
  durable sessions use.
- The change notifier takes only records of its own (slice WS-MV3b, its second review). An
  evaluation published a record of its own subclass of `SystemChange`, whose methods then ran in a
  browser tab's process when the tab read it, and from there answered the user's approval.
  `SystemChangeNotifier notify:` now copies a record into a `SystemChange` of plain data — told by
  its class, read without a message to it (the new primitive `objectClassOf`) — named after the
  notifying process's writer, and refuses anything else with `InvalidArgument`; a record a
  workspace's evaluation sends never makes it the latest writer of another writer's version. An
  actor's init turn declares only bindings its spawner had, with their values, so that an actor an
  evaluation starts by any spawn names no other writer.
- The image's own code is another writer's to an evaluation (the administrator's decision D143).
  An evaluation replaced a method of the MCP endpoint itself, and the model's next save went
  through unasked. What the build loaded and nobody changed since — every package that is not the
  application's — now counts as the writer `image`: a workspace's evaluation is refused replacing
  or removing its methods, classes and globals (`CodeChangeConflict`), and `save_method`,
  `define_class` and `remove_class` ask the user. SECURITY.md, the guide and the workflow skill now
  say what the notices, the gate and the approvals guard against: the model acting on stale
  knowledge or overwriting the user's work by mistake — no sandbox against a model that sets out to
  circumvent them, where Claude Code's permissions and the user's settings are the limit. The
  remaining paths by which a privileged process meets an evaluation's objects are slice WS-MV6.
- Plain data at the privileged processes' boundaries (slice WS-MV6, the audit of WS-MV3b's second
  review). An evaluation could still get the image's code counted as its own — a change record it
  notified itself, a direct request naming the kernel's packages the application's — and then
  replace it unasked; and any service whose reference reflection reads ran whatever it was sent:
  a private method that rewrote the writers' table, `instVarAt:put:`, an argument of a program's
  own class whose methods then ran in the service's turn as nobody, past every check. Now an
  actor's turn asks its behaviour whether it takes the selector (`Object >>
  acceptsActorMessage:`, the new primitive `actorMessageSelector`), and the change notifier, the
  package manager, the Transcript, the change journal's recorder, the listener and the sources
  writer take their protocol alone, each argument told by its class without a message to it; the
  package manager applies changes of its own classes alone, the journal records entries of its own
  class alone; `notify:` takes a workspace's evaluation's records only from the kernel's
  announcing methods, no such record makes the evaluation the writer of image code that exists —
  only what the install point found absent becomes its own —, and the application's packages are
  named once in a run. A result's print
  string, an exception's text, the Transcript's text and an evaluator's reply cross back as
  Strings — or as a text saying what was answered, "the result's printString answered a Foo, not a
  String" —, the inspector prints an object as the evaluation that left it, and an actor an
  evaluation starts through `Actor privateSpawn:spec:` carries its writer (the spawn primitive
  spawns for `Actor`'s own methods alone). What stays — a service's own protocol sent past its
  class side with another writer's words — is stated in SECURITY.md and ADR-035's notes (D149).
- Connections that send nothing no longer take a server's descriptors or its accept (slice
  WS-RJ3). A local process without a token that opened connections to `serve`'s port and kept
  them silent took every descriptor of `serve --project --mcp`'s supervisor within about six
  seconds at macOS's default limit of 256, its clients unanswered, and starved an unsupervised
  server's accept, each connection a task that polled it on one of four pool threads. A served
  port — `serve`'s, `serve --mcp`'s, the supervisor's held port, `mcp --web-port`'s — now answers a
  connection only once it has sent its request's head, or a line presenting a token; the others
  wait outside the image, at most a quarter of what the descriptor limit leaves once 64 are set
  aside (48 at 256; read at the start, without a foreign function), ten seconds each, the oldest
  closed first. A tab's WebSocket and an MCP event stream are never closed by this. An accept
  that finds no descriptor free closes a waiting connection or waits, rather than failing to the
  image or spinning; it looks for one first, since macOS's accept drops the connection it finds
  none for. Under a flood of 200 silent connections a second, a genuine request is answered
  within 0.4 s on either server, where none was answered before (ADR-035's notes of the slice).

### Added

- A Windows console's Ctrl-C, Ctrl-Break and closed window are caught (the administrator's
  decision D139; slice WS-MC4): `SetConsoleCtrlHandler`, whose handler only sets the host's flag.
  `manytalk serve` removes its token files first and then ends with `0xC000013A`, as before; a
  `manytalk mcp` run by hand stops cleanly, exit 0, its lock released and `--token-file`'s file
  removed. A Ctrl-C a server inherited ignored stays ignored; Ctrl-Break never is.

- A package's comment and requirements change through the tools (ADR-035 K.4 item 3; slice
  WS-K42). `define_package` on the base `list_packages` answered for an existing package redefines
  it — its comment and its `#requires`, an argument left out keeping the package's own, `null`
  removing the comment — and writes its `package.st`, where it took `absent` alone and a hand edit
  of `package.st` was reported as `filesChanged`. It is a code change like the others: the base is
  checked and compared again in the package manager's turn, the notices' gate holds it, another
  writer's record is replaced only on the user's word, and without a project a package the image
  was built with is the image's own code (D143). A requirement no package meets, a requirement
  cycle and, under a project, a kernel package are refused before effect; the reply carries the
  package's new base, a definition's too. A workspace's evaluation or test run is refused any
  redefinition of a package through its own `PackageManager apply:` (`CodeChangeConflict`, pointing
  to `define_package`), as before the change it could alter no existing package's record; a
  replay of a redefinition is refused where the package's requirements or comment changed since
  (a package's prior state in the change journal now carries its comment, so that a line written
  before the change is refused as stale, never replayed wrongly). The record of a redefinition is
  the new change kind `packageChanged` (`SystemChange`, the notices — with the record and its base —, the change
  journal's lines, which say `redefines`, the browser's `code.changed`); the browser's
  `code.definePackage` takes `redefine: true` for it, which the page does not send.
- The browser tools beside Claude from the plugin's own server (slice WS-CC3). `manytalk mcp
  --open` launches the default browser on the browser tools once they serve, as `serve --open`
  does, for the first image alone — never again after a restart of the image or a
  `rewind_image` —, and makes `--token-file` optional; `--browser on|off` is `--web-port 0 --open`
  in one word, a placeholder left unexpanded `off`. The plugin's new option `browser` (`off` by
  default) passes it, so that the plugin's own entry serves what needed an entry of one's own, and
  its hooks fire. A URL of another shape than the page's is never launched. A checkout's binary,
  `<checkout>/target/<profile>/manytalk`, finds the checkout's `corpus/` for a project when none
  is in the working directory or beside it, so the plugin's `manytalk` option may name it with no
  `--kernel` (ADR-035 B.2's note; the rule is narrow: the workspace's `Cargo.toml` and
  `crates/manytalk/` beside the corpus; outside a project it still finds no image). The guide's
  new section 5.1 gives the plugin's hooks to copy for an entry of one's own, says when such an
  entry is needed at all and which server to switch off when both would serve one project, with
  what Claude Code's hooks page says of a server that is not connected and of both sets firing. A
  debug build's `MANYTALK_OPEN_STUB=FILE` records the opens instead of launching a browser, for
  the tests.
- One writer name for all of one's Claude Code sessions (ADR-035 K.4 as amended; the
  administrator's decision D146; slice WS-MV8). The plugin's new option `writer`, `ClaudeMCP` by
  default, reaches the image as `manytalk mcp --writer <name>` (also `serve --mcp --writer`):
  every workspace a Claude Code session opens with its `client` is then the one writer `Claude Code
  <name>`, so that a later session replaces the code an earlier one wrote without the user's
  dialog, and D145's grant is the name's, its choice reading "replace, and don't ask again for
  Claude Code <name>", ending with the name's last open workspace. Two sessions working at once
  under one name are one writer too and replace each other's code unasked; the notices still tell
  each workspace of the other's changes. The word `session` (or an empty value) keeps a writer per
  session (D144) — Claude Code may hand a cleared option's default, so the option says to type it; a
  placeholder left unexpanded is the default; a name is visible ASCII of at most 64 bytes, not in
  a session id's shape, anything else refused at the start. The change journal's lines name the
  writer (`client`), so that the restore after a restart, and after a change of the option, keeps
  the writer a change was made under; `image_info` names the name (`writer`), and the page's
  Standing grants names a grant's writer.
- "Replace, and don't ask again for this session" (ADR-035 K.4 as amended; the administrator's
  decision D145; slice WS-MV7). The approval of an overwrite asked for a Claude Code session offers
  a third choice, in the dialog and in the browser page (in the page alone under `--approve-in
  browser`): the write is applied, and the session then replaces other writers' versions without
  asking while it has a workspace open in this image — never the image's own code, which still
  asks, and never past the notices' gate. The grant is the user's answer by the one answer path,
  kept in memory only (a restart ends it), listed in the page's Approvals view under Standing
  grants and ended there by Revoke (`approvals.revoke`; the `approval` events `granted` and
  `grantEnded`; `approvals.list` and `approvals.subscribe` answer `grants`).
- The user's approval in the browser page, beside Claude Code's dialog (ADR-035 K.4 item 6 as
  amended; the administrator's decision D142; slice WS-MV3b). Where the browser tools serve the
  same image (`manytalk serve --mcp`, `manytalk mcp --web-port`), every approval the MCP endpoint
  asks is listed in every tab: a banner over the tools while one waits and the new **Approvals**
  view (`web/mt-approvals.js`) with the dialog's text, the difference, the time left and Replace or
  Keep (Accept the files or Keep). The page's answer (`approvals.subscribe`, `approvals.list`,
  `approvals.answer`, the `approval` events) goes from the tab's session to the listener, which
  takes it only from a live tab presenting its session id (`ApprovalBoard`, `HttpServer >>
  answerApproval:decision:presenting:`), and on to the endpoint, which settles it by the dialog's
  one path; the first answer decides. A 2026-07-28 retry finds the page's answer by its
  `requestState`, and the model's repeated call by its tool, arguments and workspace; a client that
  shows no dialog is refused `approvalPending`, the approval waiting in the page, where no page
  meant `approvalUnavailable`. `--approve-in any|browser` (both `mcp`, which then needs
  `--web-port`, and `serve --mcp`; `image_info`'s `approveIn`) makes the page's answer the only
  yes: the dialog offers `continue`, which holds the call up to a minute for the page, and `keep`,
  so that a hook answering the dialog can decline, never approve. An approval's number carries a
  prefix of its endpoint's own. Keeping the page's token from Claude is the user's settings' part
  (a plugin has no permissions): SECURITY.md, the guide's section 12, the workflow skill,
  `docs/web-tools.md` and `docs/cli.md` describe it, with the deny rules to add.
- Files changed on disk under a running image, and a second process on a project read-only
  (ADR-035 K.7, K.8; the administrator's decision D140, K6 (b) and K7 (a); slice WS-MV5). Under
  every sources root (`--project`, `--sources-dir`) the host keeps each Tonel file as the image last
  read, wrote or took it in, and **refuses a write over a file changed since** — a hand edit, a
  checkout, Claude Code's own `Edit`, another process —, never overwriting it: the host writes such
  a file itself, compared before the write and again right before the rename. The image **polls**
  the files (std alone, no file watcher: a listing and a stamp per file — size, time and on POSIX
  inode and change time —, a file that differs read and hashed; the texts of a few files a poll,
  each file compared once at its hashes, in time linear in its methods; two host primitives,
  `sourcesDiverged` and `sourcesRebase`) before every MCP call and every two seconds while a browser tab is connected, and
  publishes what differs, method by method and header by header, as changes of the writer `disk`
  (`methodOnDisk`, `classOnDisk`, `packageOnDisk`), which the dependency registry turns into
  notices and views' events; `image_info` lists `diverged`. A code change of a class whose file
  changed on disk is refused before any effect (`conflict`; under the change journal J.7's
  `filesChanged`, whose text now names the new tool). **`adopt_changes`** takes the files' changes
  into the image after the user's approval by elicitation — the dialog showing each change's
  difference —, a target changed in both kept as the image's where `keep` names it; the browser's
  bar names the files and **Load from disk…** does the same on a click (`code.diskChanges`,
  `code.loadFromDisk`). The writer of what is taken in is `disk`, so a later write over it asks the
  user. A package's record and a file past a poll's limit are not taken in (restart from the
  files). The browser check gains the leg `--disk`.
- `manytalk mcp` as a supervisor, and `manytalk serve --project --mcp` supervised with its port and
  both tokens held (ADR-035 J.6; the administrator's decision D122, J4 (a), J5 (b); slice WS-RJ2).
  The command runs its image in a child process of the same binary and watches it: a health line
  five times a second from the child's host loop, a deadline for every request (30 s for a
  browsing call, `evaluate`'s `timeoutSeconds` and 30 s, `run_tests`' cap and 30 s, held while the
  image builds or an approval waits). A child that crashes or hangs is killed and a new one
  started, which recovers the session from the change journal (WS-RJ1); the calls in flight are
  answered with a tool error, tag `restarted`, naming what happened and the unit recovered to — a
  cancelled one not at all —, a legacy client's session goes on, and the old workspaces' handles answer `closed`; `image_info`
  names the restart (`restarted`). Three restarts within ten minutes stop the restarting (exit 1).
  Under `serve --project --mcp` the parent binds the port once and forwards every connection to
  the child's private listener after a handshake of two secrets per child — the parent's sent
  first, which the child's listener (`mt-net`'s `ServicePool::adopt_listener` with a `Handshake`)
  reads before it answers with the child's greeting —, so that no process that connects to the
  private port learns the greeting and none that takes a dead child's port receives a request or a
  token; the tabs and Claude Code reconnect on the same URL with the same tokens; a `POST /mcp` a
  dead child left is answered by the parent, as a JSON response or the last event of its stream. A
  deadline passed asks the endpoint (a ping) before anything is killed, so that a call waiting for
  its workspace or for an approval — Claude Code's dialog or the browser page — is no hang; the
  limits are `MANYTALK_SUPERVISOR_LIMITS`'. No foreign function is added;
  the Windows half (the child's process group, `TerminateProcess`, the forwarding) compiles and is
  tested in slice WS-MC4's visit.

- Claude Code told of other writers' changes, and the user asked before their work is replaced
  (ADR-035 K.4; the administrator's decision D140; slice WS-MV3). A read that names a workspace
  registers what it read with the dependency registry (`method_source` the method, `describe_class`
  the class, `list_classes`, `list_packages`, `implementors`, `senders`, `class_references` their
  lists, `export_tonel` the whole class or package), a write its target, and the new tools `watch`
  and `unwatch` register and drop what Claude used without reading it. Another writer's change of
  a registered target — a browser tab's save, another workspace's, an evaluation's — is a
  **notice** heading the workspace's next reply (who, when, the source and base now), delivered
  once; the **gate** refuses the workspace's code changes, `evaluate` and `run_tests` with
  `dependenciesChanged` while it has notices not yet delivered, the refusal delivering them. A write
  that would replace a version another writer made, and `checkpoint { accept: true }` over files
  that differ from the image, **ask the user** by MCP elicitation in form mode — the difference
  and a choice, replace or keep (accept or keep) —, the answer reaching the image, never the
  model: 2026-07-28's `input_required` with a single-use `requestState`, the legacy era's
  `elicitation/create` request, or with `--approval task` an MCP task waiting in `input_required`
  (`tasks/get`, `tasks/update`, `tasks/cancel`), the workspace's other writes refused
  `awaitingApproval` meanwhile; a client that shows no dialog writes nothing
  (`approvalUnavailable`), and `keep` answers `declined` with the other version. `watch_changes`,
  under `manytalk mcp --watch on` (the plugin's new option `watch`, off by default) and for a
  request with the tasks extension, is an MCP task that completes once another writer changed what
  the workspace depends on, delivering nothing; `notices { client }` gives the plugin's new
  `UserPromptSubmit` hook the counts of a Claude Code session's workspaces as its
  `additionalContext`, and `open_workspace` takes that session as `client`. `image_info` names the
  write grant's holder (the browser tabs alone under `--mcp-tools read`), the watch and the way of
  approval; `evaluate`'s description says that an earlier evaluation's owner-bound object is
  refused with `OwnershipError` and a request to `Actor current` waits until the limit. A legacy
  session's POST of a JSON-RPC response reaches the endpoint (202). The workflow skill's section 10
  and the guide's section 12 ([Claude Code](docs/claude-code.md)) say how Claude and the user work
  with it. After its review: a workspace's evaluation or test run that would install or remove a
  method another writer changed last is refused with `CodeChangeConflict` at the one install
  point; notices come in batches that fit Claude Code's limits (an error reply within 9 500
  characters), only those shown counted delivered; a resumed write passes the files check and the
  gate again, a cancelled call's approval is dropped, an accept is bound to the files' contents,
  the dialog shows every target, re-creating what another writer removed asks, replays keep their
  writer, the record of latest writers survives a restart, tasks answer only their client, and
  every write's base is compared again in the package manager's turn — in one form with the
  browser's class pane's base, an expectation list. An evaluation cannot rebind the change
  journal's writer or origin to pose as another writer. The approval dialog holds only where no
  Claude Code `Elicitation` hook or SDK callback answers it, and auto mode's classifier may approve
  a write that installs one (SECURITY.md); the approval in the browser page (D142) is slice
  WS-MV3b's, above. Since slice WS-MV3b (WS-MV3's follow-ups) an evaluation's class-level and
  global changes over another writer's version — `primDefine:`, `primBind`, `primUpdate:`,
  `Smalltalk at:put:` and `removeKey:`, `ValueClass named:…`, its own `PackageManager apply:` of a
  class change or a package's removal —, and a class one of whose methods another writer changed
  last, are refused with `CodeChangeConflict` too, and so are the tools' forms of `PackageManager
  apply:`; an actor an evaluation spawns carries its writer and workspace into every turn and its
  turns' children (`ChangeJournalCarrier` declares them as the actor's initialization environment,
  spec §13.3, the new primitive `actorDeclareEnvironment`, an init turn's alone, once), a future or
  a task inheriting them; the binding's `privateBind:` and `privateUnbind` refuse a workspace's
  evaluation; and an MCP task's id is 128 bits of entropy, its bearer handle. The browser's marks name a coarse registration's
  own owners (WS-MV2's review).

- The image's stream of code changes and its dependency registry (ADR-035 K.2, K.3; the
  administrator's decision D140; slice WS-MV1). `SystemChangeNotifier` numbers every change it
  publishes (`seq`, in acceptance order), names its package and who made it (the change journal's
  writer: `workspace w…`, `browser session 3`, `evaluation in …`), and keeps the latest 1 024 for
  replay. A browser tab's `changes.subscribe { since? }` answers the latest `seq`, replays from
  `since` and pushes `changes.changed` and `changes.gap`; `code.subscribe` stays. Every code change
  announces itself: the code-modification primitives' own selectors (`primAddSelector:withMethod:`,
  `primRemoveSelector:`, `Behavior primDefine:`, `primBind`, `primUpdate:`,
  `ValueClass primNamed:…`, `Smalltalk primAt:put:`, `primRemoveKey:`) now announce as the public
  selectors do, over private primitive methods (`privateAddSelector:withMethod:` and kin) which the
  build's load step and `PackageManager`'s sequences use — sent from anywhere else, a private method
  announces as its `prim…` selector does —; what an evaluation changes through them becomes an
  `#installed` journal entry, and a change through a primitive method a program compiled under its
  own name shows as a gap at the next flush (the notifier counts the epoch's advances against its
  records). Records carry their time, the stream a life that a page's `since` comes with, and a
  recovery's text lists the class and global changes it does not make again. The registry, classic
  dependents (D6): `CodeAspect` values (a method, a class's definition, comment or protocols, a
  package's classes or record, the packages, the implementors, senders and references lists, a whole
  class or package) with `addDependent:` and `removeDependent:`, and `CodeDependent`s — a workspace,
  or a tab's view — told `update:with:from:` (an actor) or the triple on a queue — once per change,
  never their own change, at once for a change between a read and the registration — within 2 000
  registrations a workspace and 500 a tab (coarsened to the class, then the oldest implicit dropped
  and told), at most a queue's notices before one gap mark, ending with their target, workspace or
  tab. The browser's views and Claude Code's registrations, watch and notices build on it (WS-MV2,
  WS-MV3).

- The browser follows the image's code as several writers change it (ADR-035 K.3; the
  administrator's decision D140; slice WS-MV2). The browser registers what it shows with the
  dependency registry (`changes.watch`, a view of its own) and updates when it changes, by any
  writer, naming who and when ("changed by Claude, workspace w2, 10:42"); a gap — a full queue, a
  reconnection — reloads what it shows and checks the open editor against the image. An editor with
  unsaved text over a method or class changed underneath, a save refused `stale` and a New pane
  whose target appeared meanwhile (saved with the base `absent`) open a compare view — base, theirs
  and yours side by side — with Keep mine, Take theirs (Put mine back undoes it) and Merge: nothing
  is overwritten unseen, and the second save that overwrote is gone. The Protocol field counts as
  unsaved text, and unsaved text survives a reload. A new **Changes** view lists the image's changes
  newest first by who made them, each with its difference to the version before (`changes.list`,
  `changes.versions`), and **Follow** opens each method a workspace saves as it saves it; the lists
  mark what Claude's workspaces depend on (`changes.marks`); the Processes view hears the sessions'
  activity as it happens (`activity` events from the listener: sessions and workspaces opened and
  closed, evaluations started, ended and cancelled). A new version of a class, its removal and its
  definition under the name count as a change of each of its methods, so a save on an epoch read
  before is stale; a class pane's base — its header, its comment and its deciding parts — is
  compared in `PackageManager`'s turn, and a class removed under it is a conflict. The browser
  check's `--edit` leg covers the compare view, the bases, a gap, the Changes view, Follow, the
  marks and the activity.

- Recovery: snapshots and the change journal (ADR-035 J; the administrator's decision D122; slice
  WS-RJ1). Under `manytalk mcp --project` and `serve --project --mcp` the project's
  `build/journal/` keeps every code change, evaluation, test run and method an evaluation
  installed, one JSON line each appended before its reply through a recorder actor (`McpJournal`)
  and a confined `fileAppend`, and a snapshot of the sources root at each unit's close: the new
  MCP tool `checkpoint` (no content in its answer) arms an end intent, and the unit closes at the
  next moment no call is in flight. A start that finds the last session without its clean stop
  recovers it before the build: the image's own writes since the last unit taken back from the
  store, hand edits kept, the methods evaluations installed installed again (unwritten, reported),
  and what followed offered to `replay_entry` and `replay_unit`, each change made again only if its
  target is as the entry found it. Before every call the endpoint compares the sources root with
  its last snapshot and its writes: a file that no longer matches — Claude Code's rewind, a
  checkout, a hand edit — refuses the code tools that write its class or package (per target,
  ADR-035 K.6; a file a removal asked to delete is expected), naming the unit the files match, and
  `rewind_image` rebuilds the image from that unit in the same process, the channel kept (under
  `serve --mcp` it asks for a restart); no unit closes over files the image does not hold, and
  the refusal asks the model to tell the user (accepting them waits for WS-MV3's approval).
  `checkpoint` is in the read-only profile too: it writes the journal, not code. The journal is read as untrusted data (every line validated, a line that fails set
  aside), owner-only (0700 and 0600 on POSIX), capped at 256 MiB, five sessions kept; every line
  names its session and its writer. Six host primitives (`SystemJournal`: `fileAppend`,
  `sourcesSnapshot`, `sourcesCompare`, `sourcesWritten`, `journalRecovery`, `journalEntry`), four
  tools added to toolset 1 (`checkpoint`, `replay_entry`, `replay_unit`, `rewind_image`); the
  plugin gains `hooks/hooks.json` (`Stop` and `UserPromptSubmit` call `checkpoint`, 5 seconds,
  no content), the user's command `/manytalk:rewind-image [unit]` and the workflow skill's
  recovery section, and `tools/plugin_check.py` checks the hooks' and the commands' tools.

- `manytalk mcp`, the stdio host of the MCP endpoint (ADR-035 C.3, J.9; the administrator's
  decisions D119, D122 and D127; slice WS-MC1b): Claude Code — or any MCP client — starts the
  command and talks to the image over standard input and output, one JSON-RPC message a line,
  standard output carrying nothing else; the build's messages, the Transcript and the command's
  notes go to standard error. With `--project <dir>` it takes the project's lock
  (`build/mcp.lock`: a second start refused naming the holder, a gone holder's lock taken over),
  removes the temporary files an interrupted write left in the sources root, builds the image
  afresh and grants the endpoint's code tools the sources root; without a `project.st` it serves
  the kernel image with no grant and no lock. The end of standard input, `SIGINT` and `SIGTERM`
  stop it cleanly — every workspace's evaluation cancelled and every workspace closed, the
  Transcript drained, the lock released, exit 0 — within Claude Code's window; the signals are
  caught with `signal` from the C library behind `mt-platform`'s `on_termination` (D127, ADR-007's
  note). `--list-tools` prints the tool table, one definition a line; `--web-port <n> --token-file
  <file>` shares the image with the browser tools, the URL with its token in the file alone (mode
  0600, removed at the stop), and a tab's **Cancel…** of a workspace's evaluation reaches the
  endpoint; `--trace-file <file>` copies every line in and out to a private file. The image
  reaches the channel through two host primitives, `stdioReadLine` and `stdioWriteLine`
  (`SystemStdio`), which only the process serving the endpoint may use; a line over 1 MiB is
  answered as a parse error, and standard error passes a bounded writer thread, so that a client
  that does not read it never holds the image up. The command keeps its image's body apart from
  the channel and reports its host loop's progress, so that WS-RJ2's supervisor can run it as a
  child.
- Tests in the running image (ADR-035 E.3, E.4, E.6, J.9; slice WS-MC2): `ToolSession`'s
  `test.run` runs SUnit tests in a turn of the session's evaluator — cancelled as an evaluation
  is —, by default the application's packages' (a package, a class or a selector narrows it,
  `kernel` true adds the kernel's), each test isolated under a time limit (10 s by default) with
  `manytalk test`'s hygiene between tests (Level 0's predictor reset, a script the test installed
  uninstalled — known by identity —, the fault-injection scope cleared, the change journal's
  recorder put back, the `Transcript` drained), also when a run is cancelled; it answers the
  counts and each test's outcome, message, stack and time, at most a thousand listed. The MCP tool
  `run_tests` (toolset 1, now 28 tools) maps onto it, reports the tests done as progress, extends
  its deadline at each test's end up to a cap for the whole run, answers a run its cap or a cancel
  ends with its partial counts, and keeps its reply within Claude Code's 50 000 characters; every
  run passes the change journal's seam as a `#testRun` entry. It is the application's quick
  check: kernel tests need `manytalk test`'s fresh process, and their failures in a live image are
  expected. `TestRunner` gains the selection, the limit (a watchdog over the test task's
  cancellation capability), the hygiene and hooks before and after each test, and records an
  isolated test's failure as data without the report of an unhandled exception. In an image served
  by `serve` or `mcp`, `runSchedule:during:` skips: a schedule script would steer every process of
  the image. Two primitives: `scheduleInstalled` and `faultClear`.
- Streamable HTTP for the MCP endpoint, `manytalk serve --mcp` (ADR-035 C.5, D.3, D.5, E.4; the
  administrator's decisions D119 and D122; slice WS-MC3): `POST /mcp` beside the browser tools on
  the same image, so that Claude Code attaches to a running image a browser tab may share. Both
  eras are served — 2026-07-28 statelessly, its `MCP-Protocol-Version`, `Mcp-Method` and
  `Mcp-Name` checked against the body (`400` with `HeaderMismatch`), and the legacy revisions in a
  session named by `Mcp-Session-Id` (`DELETE` ends it) —; a request with a `progressToken` is
  answered as an event stream of its progress and then the response, and a modern client's closing
  of the stream cancels the request. The endpoint has **a token of its own**, the MCP token,
  presented only as `Authorization: Bearer` on `/mcp` and written alone to `--mcp-token-file` (by
  default `~/.manytalk/tokens/<port>.mcp.token`, mode 0600, removed at a clean stop); each token is
  refused on the other's routes (`401` with `WWW-Authenticate: Bearer` on `/mcp`, `403` on the page
  and `/ws`). `manytalk mcp header (--token-file <file> | --port <n>)` prints the header for
  Claude Code's `headersHelper`; `--mcp-tools read` serves the read-only profile, over HTTP a
  boundary, and `manytalk mcp --mcp-tools read` the same profile over stdio; `serve --token-file`
  writes the page's URL with its token to a private file. An evaluation's limit and a test run's
  cap are at most 240 s over HTTP. Both tokens are now made by the command, apart from the image's
  body, so that a supervisor can hold them (J.9).
- The Claude Code plugin `manytalk` (ADR-035 H; the administrator's decision D119; slice WS-CC1),
  in `claude-code/`, a marketplace of one plugin: its MCP server `image` starts
  `manytalk mcp --project` for the session's project (a call's wall clock 1 560 s, above the
  image's own bound), its one option `manytalk` names the binary, and six skills —
  `manytalk:workflow`, `language`, `concurrency`, `testing`, `diagnostics` and `converting` —
  teach the loop of orienting, changing code through the code tools, trying, testing and proving
  the files with `manytalk test --project`, and the language beside standard Smalltalk; the
  workflow skill grants the read-only tools for its turn. Installed from a release's
  `claude-code/` with `claude plugin marketplace add` and `claude plugin install manytalk@manytalk
  --scope project` ([docs/claude-code.md](docs/claude-code.md)). `tools/plugin_check.py`, in
  `scripts/check.sh`, holds it to the release: the manifests at the workspace's version, every tool
  a skill or the page names in the image's table (`manytalk mcp --list-tools`), the generated
  table of the tools, every example a skill marks evaluated to what it shows, the server's
  instructions within their bound; `claude plugin validate --strict` only under
  `MT_PLUGIN_VALIDATE=1`. The evals — a case per skill and per rule, mocks of the server, three
  cases against a real server on a scratch project — are the administrator's to run on their own
  account, their scores advisory. `scripts/package.sh` carries `claude-code/` in the archive.
- The guide **Developing applications with Claude Code**, `docs/claude-code.md` (ADR-035 G; the
  administrator's decision D119; slice WS-CC2), grown from the plugin's page: what it is and is
  not; setup on macOS from the release archive — `~/manytalk/current` linked to the release,
  `manytalk` linked into `PATH`, a first project, the marketplace and the plugin, the read-only
  tools allowed, the first session —, and on Windows in PowerShell (to be walked through in slice
  WS-MC4's visit); attaching to a running image with `manytalk serve --project . --mcp` and a
  project's `.mcp.json` whose `headersHelper` is `manytalk mcp header --port`; the workflow; the
  tools and resources in a table generated from the image, which `tools/plugin_check.py --write`
  renders and the check holds to the image; security and permissions — the two tokens and their
  paths, the allow rules by name, the read-only profile and the deny rules for an attached agent
  the profile should hold (the shells, writes, the token files, the plugin's own server) —;
  troubleshooting; testing ManyTalk this way, with a wrapper that traces a session; and recovery
  (WS-RJ1's journal, units and `checkpoint`, a crash's offered entries, `filesChanged` and the
  rewind, the journal's privacy). The project's lock is stated as today's behaviour, to be
  replaced by ADR-035 K (D139, D140). The README, `getting-started.md`, `docs/cli.md`,
  `docs/web-tools.md`, `SECURITY.md` and the glossary (MCP endpoint, MCP token, toolset, MCP
  workspace) point to it, and the workflow skill names the attached server beside the plugin's.
- Zoning's readings and outcome, documents only (ADR-033 D.4, D.5; slices WS-Z3r and WS-Z4; nothing
  of zoning ships, the store site stays a no-op): in `crates/mt-conformance/benches/RESULTS.md` the
  release machine's readings of the prototype's two stages, an image zone and then tenuring, each
  against its base — per counted sample the MiB copied, the pause number and the share under both
  executors, rung 3 and the `serve` soak beside, §34.4's baseline at two layouts, ADR-032 G.3's
  guard rows and G.2's shapes —; in ADR-033 the notes of slices WS-Z3a, WS-Z3b and WS-Z3r and the
  outcome by D.5's table, both stages in its row "None: the trade stated per sample", with the
  integrator's recommendation; the administrator's decision whether zoning is built waits for a
  frozen code region's prototype and readings (D133).
- The frozen code region's prototype, the measuring build `frozen` and its verifiers (ADR-033's
  stage C; slices WS-Z5 and WS-Z5r; D133): the image's immutable objects in a region formed at every
  load that no collection copies or traces, its outward slots listed at the load, no store barrier;
  read in holds on the release machine beside stages I and T (RESULTS.md). Small programs copy 5 to
  22 % of the base's MiB and the `serve` soak 5.7 %, with no D92 number failing where the base
  passes. The default build is unchanged; the administrator decided to build stage C (D135).
- Stage C's build planned, documents only (ADR-033's amendment "Stage C's build", slice WS-FC0;
  D135, D136): the region in the shipped build, on by default with `--gc-frozen-code off` its
  opt-out, and its diagnostics; Windows' arm; the re-form, which reclaims the region's dead code
  and folds surviving new code in; the verifiers as gates; a bounded look at the heap rule's
  budgets at 15 workers; the readings on the release machine and both x86-64 machines; release
  0.6.0, main's MCP commands in it as a preview; about L, before J0. Nothing changes in the shipped
  build yet.
- The frozen code region in the shipped build (ADR-033 stage C, H.3; D135, D136; slice WS-FC1):
  `--gc-frozen-code on|off` (or `MANYTALK_GC_FROZEN_CODE`) on `run`, `test`, `serve`, `verify
  --fixpoint` and `mcp` has the session's load lay the image's code — its methods and blocks,
  their literals, the Symbols and the completed values, about 13 MiB of the kernel image's 13.9 —
  out in a region no collection copies or traces. **Off by default for now**: slice WS-FC4
  switches it on once Windows' arm is built (D136, H.4); on Windows since slice WS-FC2 (below).
  `RuntimeDiagnostics frozenCode` answers `{ setting. words.
  objects. outwardSlots. formMillis. loadMillis }`, what the region cost the load and what the
  whole load took (primitive `frozenCodeStats`). A heap with the region does
  not save: `ImageError::FrozenRegion` names G.5 where the prototype asserted. The prototype's
  feature `frozen` and its `MANYTALK_FROZEN=0` are retired; the report and the floor's
  alternative read move to the measuring build `frozen-knobs`, and `frozen-verify` keeps the
  region verifier. At `off` the collector behaves as before: the image suite's counts, the
  fixpoint and C.4's determinism are main's.
- The frozen code region's re-form (ADR-033 G.7, H.9; the administrator's decision D136; slice
  WS-FC3): `RuntimeDiagnostics collectCodeGarbage` (primitive `collectCodeGarbage`) re-forms the
  region in one stop — a full mark from the roots with the region traced and its outward list no
  root, the methods replaced since the load or the last re-form and what only they reached reclaimed
  by a slide over the region, the code installed since folded in above it, then the collection's
  copy, which no longer copies what was folded; under a ceiling and `auto` a collection whose copy
  B.2's test refuses tries one where the estimate of the region's garbage — the words of the
  region's methods replaced or removed at an install since — covers the shortfall, and a re-form
  whose copy the test still refuses is declined. Re-saving `Kernel-Compiler` whole, then a re-form:
  102 057 words reclaimed and 102 053 folded, the region at its load's words, each later collection
  copying 106 568 words where it copied 208 621. `RuntimeDiagnostics frozenCode` adds `reforms.
  declined. reclaimedWords. foldedWords. lastReform` (the last one's pause by phase); `gc-log`
  records a re-form's phases (`cause=code-garbage`, `reform=1`); the measuring build `frozen-knobs`
  re-forms every n-th collection under `MANYTALK_FROZEN_REFORM=<n>`, and `frozen-verify` seeds seven
  defects of the re-form (`MANYTALK_FROZEN_DEFECT=fold-tag`, `fold-forward`, `fold-outward`,
  `fold-symbols`, `reform-map`, `reform-ids`, `reform-slide`), each caught by its verifier, checks
  the mark at several threads against one and the region's slide against a layout oracle, and writes
  the region verifier's exit line; `MANYTALK_FROZEN_ROOM` (`frozen-knobs`) caps a fold for the tests
  of H.9's cut. The serial oracle `Copier` maps the region's references after a re-form as the
  parallel copy does. The region is reserved beyond its load's words, four times them and at least
  64 MiB of address space.
- The frozen code region on Windows (ADR-033 H.3; ADR-024 B.6, ADR-034 C.6 as amended; D124, D125,
  D126, D136; slice WS-FC2), where `--gc-frozen-code` had no effect: the load forms the region and
  a re-form re-forms it as on macOS and Linux. On the reservation arm the region is a reservation
  of its own beyond its load's words, committed up to them alone (15.55 MiB, 2 038 557 words in
  193 328 objects with 22 384 outward slots, of the kernel image's 64 MiB reservation) and by each re-form's fold as it adds to them, the pages above a
  re-form's new top given back; a fold whose commit the system refuses folds nothing, counted as
  cut. The heap's commit charge counts the region once, beside the compaction's side tables and
  never cut, so that `--heap-limit` holds the semispaces, the tables and the region together.
  Under `--zeroed-semispaces` the semispaces stay half the ceiling and the region's words lie above
  it, as the side tables' do (D126). The count-up's scratch heap lies four strides up there too.
- The frozen code region's verifiers as gates (ADR-033 G.8, D.4, H.3; slice WS-FC4):
  `scripts/check.sh`'s verifying binary (`target/barrier-verify`) adds `frozen-verify` to
  `barrier-verify` and `heap-verify`, and its quiet-tail runs under `MANYTALK_GC_STRESS=10000` form
  the region (`--gc-frozen-code on`, stated) — the reference executor, 15 workers and
  `--gc-compact always` at 15 workers —, the region verifier after every collection, with one run
  more under `--gc-compact always` at `off`; the quiet tail runs `cargo test --features
  frozen-verify` (the region's four seeded defects), and lane L lints `frozen-knobs`,
  `frozen-verify` and `frozen-census`. The release gate's step 0 builds the verifying binary as a
  fifth build, and step 1d runs its four runs at the machine's counts and every aligned comparison
  and determinism test, copying and compacting, with the region formed and again at `off` (parts
  named `-off`); `tools/gc_checks.py aligned` and `determinism` take `--gc-frozen-code on|off`,
  stated on every run, the oracle's too, and no run inherits the variable from the environment.
  The serial oracles know the region, where they refused a heap with one: `Copier`
  (`copier-oracle`, ADR-032 A.2) and the layout oracle (`MANYTALK_SLIDE_ORACLE`, ADR-034 E.4)
  leave it in place, take its outward list among the roots and keep a key, a weak referent and a
  Symbol in it as reached, checked against the parallel copy and the compaction by `mt-heap`'s
  `frozen_tests`. The gate's first run found the compaction's shadow slides (D132) taking a
  reference into the region in a shadow's buffer for the semispace's, which aborted a compaction
  at more than one thread whose slide was cut into shadows at `--gc-frozen-code on`: the buffer's
  rewrite has the region's address test now, with a test. The region verifier of the test build
  reads bitmaps where it built two hash sets after every collection.
- The heap rule's budgets with the frozen code region looked into, documents and a measuring probe
  only (ADR-033 H.3, H.5; the administrator's decision D136, question 3; slice WS-FC5): at 512 MiB
  and at 1 GiB at 15 workers stage C can make one loop collection more than at `off` where its
  cheaper copy keeps B* under the floor — on one binary 4 against 3 at 512 MiB in 4 of 5 runs, 22 %
  more MiB copied, each pause shorter but the share higher at equal copy threads (2.32 to 2.44 %
  against 2.15 % at 15 threads; at 1 GiB and 8 threads 3.10 to 3.13 % against 1.94 to 1.96 %;
  WS-Z5r's 512 MiB figure was two runs' mean) —, a known limit of stage C by the administrator's
  decision D138; the 1 GiB footprint under the reference executor is the touch-ahead after the
  setup's request, not copying, fixed under Changed. The measuring build `gc-log` writes the heap rule's inputs per collection
  (`gc-rule:` lines); the look's two options are retired with D138 (slice WS-FC6).
- Claude Code and the browser on one image designed, documents only (ADR-035 section K, slice
  WS-MV0; the administrator's decision D139 and their direction of 2026-11-24; revised after an
  independent review): a dependency registry — the methods, classes and packages an MCP workspace
  read or named with `watch`, and what each browser view shows, registered as dependents in the
  classic form (`addDependent:`, `update:with:from:`) —, so that the user sees Claude's changes as
  they happen and edits in the browser while Claude works; every code change announces itself, the
  code-modification primitives included; Claude's next call that changes or runs code waits until
  it has been told of every change to what it took into account, the notices travelling in the
  replies and, where Claude Code serves MCP tasks (a public beta), pushed by a watch task; a write
  that would replace another writer's version asks the user through MCP elicitation; a read-only
  lock for the browser offered as an alternative; two processes on one project as the secondary
  case. Its eight questions decided as recommended (the administrator's decision D140): slices
  WS-MV1, WS-MV2, WS-MV3 and WS-MV5 to build, no read-only mode. Nothing changes yet:
  `manytalk mcp --project` and `serve --project --mcp` keep the project's lock until the slices are
  built.

### Changed

- A writer overwrites its own code without the user's approval; the writer of an MCP change is the
  Claude Code session that made it (ADR-035 K.4 as amended; the administrator's decision D144;
  slice WS-MV7). Every workspace that `open_workspace`'s `client` names for one session — and the
  same session after `claude --resume` or a restart of the image or its supervised child — is one
  writer: the approval and an evaluation's `CodeChangeConflict` compare writers, no longer
  workspaces, so Claude Code changing its own code in a later workspace is no longer asked. The
  change journal's lines name the session (`client`), the record of latest writers restored at a
  start names it too, and a session a crash continued or a rewind recovered keeps the session
  before's writers under its own. Every tab of the browser page is one writer, the browser. Another
  session, the browser, files on disk and the image's own code are other writers as before; the
  notices and the base stay per workspace; a workspace without a `client` — a UUID, bound over
  stdio to the session the plugin's prompt hook names, so that a forked session passing its
  parent's id is told `clientRefused` — is a writer of its own. A new session carries the latest
  writers into its journal's first line (the new kind `writers`), so that the record outlives
  sessions that change nothing; `image_info` names no workspace's `client`. A keep stands before
  the grant: an answered approval is read before it, and leaves the page.

- The project's lock is a marker that refuses no start (ADR-035 C.3, C.5 and K.7 as amended; the
  administrator's decisions D139 and D140, K6 (b); slice WS-MV5). Every `--project` of `manytalk
  mcp` and `manytalk serve` takes it, a browser-only server's included; a second process for the
  project — a second Claude Code session, the plugin's own server beside an attached one — is no
  longer refused but serves the project read-only: it names the writer and how to attach to it
  (`build/mcp.writer`) on standard error, in `image_info`'s `readOnly`, in a banner of the page and
  in the refusal of every write (`readOnly`), keeps no change journal, and builds and loads an image
  of its own (`build/<name>.readonly-<pid>.mtimage`). When the writer ends, the next start writes.

- **The MCP endpoint's toolset 2** (ADR-035 E.10, K.4 item 3; slice WS-MV3): every write —
  `save_method`, `remove_method`, `remove_protocol`, `define_class`, `remove_class`,
  `define_package`, `remove_package` — requires `workspace` and `base`, the token `method_source`,
  `describe_class` or `list_packages` now answers (`absent` for a new target); `save_method`'s
  `epoch` and `remove_protocol`'s `selectors` give way to `base` and `bases`, a `define_class`
  method item carries its `base`, and a write's reply answers the new base. A target changed since
  its base is refused `stale`. A reply naming a workspace heads its notices where toolset 1 ended
  with `changesElsewhere`, every change by anyone else: a workspace now hears of changes to what it
  read or watches, and of the endpoint's lost records as a gap notice.

- **A method is installed only in the class it was compiled for or a subclass of it** (the
  administrator's decision D141; §28.3, active storage safety; slice WS-K40):
  `addSelector:withMethod:` and `primAddSelector:withMethod:` — and with them `PackageManager`, the
  browser, MCP's `save_method` and `manytalk build --project`'s load step, which all compile for the
  class they install in — refuse any other with `InvalidArgument` naming §28.3, before any effect:
  the code-modification epoch does not move and nothing is announced. A method of another hierarchy,
  a subclass's method installed in its superclass and an instance-side method installed in the class
  side, or back, were installed before, and a receiver-variable store in one wrote whatever slot of
  the receiver its index named — a closure's outer context among them. Installing a method compiled
  for an ancestor, the class itself or, for a metaclass, `Object` is unchanged; a program that
  installed methods across hierarchies compiles them for the class it installs them in.
- **The `Host` and `Origin` rules** (ADR-035 D.3; slice WS-MC3): every request to `manytalk
  serve` — the page, the assets, `/ws` and `/mcp` — must name the server in its `Host` header,
  `127.0.0.1:<port>` or `localhost:<port>`, else `403`, and a `/ws` upgrade or a request to
  `/mcp` carrying another `Origin` than the server's is `403`, both before any token is read: a
  page that DNS rebinding points at the loopback fails first. Browsers on the printed URL send
  both as required; a script that sends `Host: 127.0.0.1` without the port is refused.
- **`manytalk serve` removes its token files on `SIGINT` and `SIGTERM`** (the administrator's
  decision D134; ADR-035 D.3; slice WS-MC3b): Ctrl-C and `kill` still end the server at once and
  with the same status, but first remove the files it wrote and still holds — the page's
  `--token-file` and, under `--mcp`, the MCP token's —, so that `manytalk mcp header --port` no
  longer prints a dead token after them. The handler is D127's (`signal`, one atomic store each
  for the signal and the flag); a watcher thread removes the files and ends the process as the
  signal would have (`mt-platform`'s `end_by`: the default disposition put back, the signal sent
  again by `/bin/kill`); a signal the process started ignoring, as a script's background job has
  `SIGINT`, stays ignored. `SIGKILL`, a crash, `SIGHUP` and a Windows console's Ctrl-C still leave
  the files (ADR-007's note).
- `manytalk serve --project --mcp` takes the project's lock, `build/mcp.lock`, as `manytalk mcp
  --project` does (ADR-035 C.3, C.5; slice WS-MC3b): one MCP endpoint writes a project's sources,
  a second Claude Code session attaches to the server, and a `manytalk mcp --project` or a second
  `serve --project --mcp` for the project is refused naming the holder.
- `SIGHUP`, what a closed terminal sends, is caught as `SIGINT` and `SIGTERM` are (the
  administrator's decision D139; slice WS-K38; ADR-035 C.3, D.3; ADR-007's note of 2026-11-24, no
  foreign function added): `manytalk serve` removes its token files and ends as `SIGHUP` ended it
  before, and `manytalk mcp` stops cleanly, its lock released. `mt-platform`'s `TerminationSignal`
  gains `Hangup`, and both wrappers install D127's handler for it; both commands leave an ignored
  `SIGHUP` ignored, so `nohup manytalk serve …` keeps serving after its terminal closed. A Windows
  console's Ctrl-C still leaves the files: catching it needs `SetConsoleCtrlHandler`, which D139
  approved, to be built and tested in slice WS-MC4's Windows visit (ADR-035's notes of slice WS-K38
  hold its design).
- Every route of `manytalk serve` but `/mcp` refuses a request that declares a body before reading
  it — a `GET` 400, any other method 405 — and on `/mcp` a malformed `Content-Length` is 400 (it
  was 413), the 413's message the error's own text, `Parse error: request body larger than
  1048576 bytes …`, where it read `Parse error: Error …` (slice WS-MC3b, the re-check of WS-MC3).

- The compaction's slide bounds its chains of waits (ADR-034 A.4 as amended; the administrator's
  decision D132; slice WS-RC6): a region whose chain would pass 256 regions becomes a **shadow**,
  which slides into a buffer of its own, waiting for none, and is copied back once its own waits are
  done; a shadow whose waits end before a thread takes it slides in place. The buffers are a pool of
  one 32 KiB buffer for each copy thread the heap may run with — the start's count or the most
  `RuntimeDiagnostics copyThreads:` takes, the processors less one, whichever is more —, at most a
  128th of its memory, made and counted with the side tables, whose region record shrank to 32
  bytes (352 bytes per region): C′ is (the ceiling − the pool) × 16 384 ÷ 16 736, the machine's,
  the same at every start on one machine — at the release machine's 32 GiB and 15 threads about
  31.33 GiB (31.31 before); at 64M 8 152 026 words there, where it was 8 208 250.
  The cap bounds the plan's chains at 257 regions; the buffer a thread bounds the run's, which reads
  a buffer's reuse as a wait, at about n ÷ T + 256 for n regions slid at T threads (4 160 regions:
  1 093 at 4 threads, 514 at 15, where one buffer left 2 120). The layout is unchanged at any thread
  count; the words a shadow buffers are copied twice. 0.5.0's known limit "A heap that slides nearly
  whole waits in one long chain" is so bounded: on the administrator's Linux machine the `switch`
  row's longest slides took 0.06 to 0.19 of the base's (265 against 15.8 ms where A.4's chain ran to
  35 429 regions, at half the base's copy threads) and the `compact` row's at 1 GiB, f 0.999
  scattered, 0.49 and 0.44 at 63 and 127 threads (16 gain little there: 0.95); what stays of it:
  regions of objects larger than two regions are never shadowed, so a run of them still waits in one
  chain, each step one object's move, its slots rewritten in pieces off the chain. The `gc-log`
  record's `chain=` is the plan's chain with the cut, beside `chain_run=` and the shadows' counts;
  `MANYTALK_GC_WHATIF=1` adds `chain_uncut=` and WS-RC5's dense-prefix what-ifs, measuring work kept
  off the measured pause by default.
- **The measuring build `zeroed-semispaces`' tests on Windows** (WS-RC3's review, n7; slice
  WS-W1): `docs/development.md` names the run — every package but `manytalk` at 16 test threads,
  then `manytalk`'s tests one at a time. The build commits a heap's two semispaces whole, twice its
  ceiling: 4 GiB an image `executor.rs` opens, half the machine's memory a `manytalk` process at the
  default ceiling; at cargo's default threads on the administrator's Windows machine the tests side
  by side reached the system's commit limit (`serve`, `test_cmd` and `mcp` failed at their start,
  `executor.rs` within 160 GiB of commit). Four tests that assert what the build does not do are
  ignored under it: three of `mt-heap`'s, which assert a give-back its zeroed allocations do not
  make, and one of `lookup`'s, whose empty standard error the default ceiling's refused commit
  breaks with its notice (ADR-032 E.9).
- **A requested collection's touch-ahead expects no growth** (ADR-032 F item 3 as amended; the
  administrator's decision D138; ADR-033 H.5; slice WS-FC6): after `RuntimeDiagnostics
  collectGarbage`, `collectCodeGarbage` or a save's collection the idle semispace is touched ahead up to the live words
  and the copy's tails, no longer up to their growth since the last collection, which a request
  does not predict; after a full-space collection nothing changes. Rung 10 at 1 GiB under the
  reference executor peaks at 4 484 MiB with the frozen code region where it peaked at 5 006,
  below the 4 534 without it (now 4 481); no collection point moves, and the other cells read the
  same. The measuring builds' `MANYTALK_FROZEN_FLOOR=own` (`frozen-knobs`, with the bench's `:own`
  key) and the probe's `MANYTALK_FC5_TOUCH` and `MANYTALK_FC5_BSTAR` (`gc-log`) are retired.
- **The frozen code region is on by default** (the administrator's decision D136; ADR-033 H.3,
  H.4; slice WS-FC4's last commit, after Windows' arm, slice WS-FC2): `run`, `test`, `serve`,
  `verify --fixpoint` and `mcp` lay the image's code out at the load in its region unless
  `--gc-frozen-code off` (or `MANYTALK_GC_FROZEN_CODE=off`) opts out, and `RuntimeDiagnostics
  frozenCode` answers `#on` by default. What a program may observe is unchanged but the
  collector's work and that record; `build` forms no region, as before.

### Fixed

- `manytalk serve --project --mcp` served nothing on Windows (slice WS-MC4): its image's child
  built the project and then waited for ever, asking what its standard input was while its own
  reader held the parent's pipe, which Windows makes such a query wait for. The child no longer
  asks. Found by WS-MC4's Windows visit, which ran `tests/supervisor.rs` there for the first time.
- A Tonel file saved with a UTF-8 byte-order mark, as editors on Windows may save one, is read as
  without it (slice WS-MC4): the build refused it, and the poll listed it as a file that does not
  read as Tonel text, its changes not taken in.
- A file rewritten with the same size within a moment of its last write is seen as changed on
  Windows too (slice WS-MC4): a stamp there is the size and the time alone, which NTFS takes from a
  clock that ticks every few milliseconds, so the change journal's compare and the sources' poll
  missed such a rewrite. A file modified within the last two seconds is now read and hashed
  whatever its stamp.
- A console whose window went without its close event no longer leaves `manytalk serve`'s token
  files behind (slice WS-MC4): Windows answers every write to it `ERROR_PIPE_NOT_CONNECTED`, which
  is now a reader gone, as a broken pipe is, where the stop's next line panicked.

- A retry of a call that asked the user's approval is the same call whatever the order of its
  arguments (slice WS-MV9; the TESSERA session's observation 5). Under the 2026-07-28 revision
  Claude Code asks by retrying the call; the image compared the retry's arguments with the first
  attempt's as its JSON writer wrote them, in an order that hangs on the order the keys came in,
  so that a `define_class` whose retry sent `base` before `definition` was refused at once
  `approvalExpired`, nothing written, though the model had sent it once. The arguments are now
  compared with every object's members in the order of their keys.
- An approval's question that nobody answered is withdrawn with the approval (slice WS-MV9; ADR-035
  K.4 item 6; a look at a save the TESSERA session saw held for 26 minutes). In the legacy
  revisions the image asks by an `elicitation/create` request; when the approval expired after ten
  minutes, was answered in the browser page, or its call or workspace ended, the call was answered
  but the request was never withdrawn, so the client's dialog stayed open for an answer nobody
  took, and `manytalk mcp`'s supervisor, which holds every deadline while a request of the
  image's waits for the client, held them for the rest of the image's life: a hang after it was
  never detected. The image now cancels its request (`notifications/cancelled`, before the call's
  answer) — a client that honours the cancel closes its dialog —, and the supervisor counts a
  request the image cancelled as answered, and one open longer than the approval's ten minutes
  and a minute as answered too. When the image dies with a question open, the supervisor
  withdraws it toward the client, and a restarted image names its questions afresh, so that a late
  answer to the dead image's dialog is taken for none of the new one's (before, both were
  `manytalk-approval-1`, and the late answer decided the new question). Every way of
  asking — the legacy request over standard input and HTTP, the 2026-07-28 retry, `--approval
  task`, `--approve-in browser` with no tab, a client without a dialog — answers the held call at
  the ten minutes, withdraws the approval from the page and serves the workspace's next call; the
  held save itself was not reproduced on main or on the tree the TESSERA session ran.
- A class whose class side overrides `name` is browsed, edited, written to its file, removed and
  recovered like any other (slice WS-K43; a finding of the TESSERA session). The tools named a
  class by what its `name` answers, so one legal method made the class "retired" to
  `describe_class` and `method_source`, its methods read-only and its file unwritten ("no class
  named …"). Every place where the code tools, the change records, the journal, the files, the
  Tonel export and the in-image compiler take a class's name now reads the name it was defined
  under through `Behavior nameOf:` — the new primitive `behaviorNameOf`, which takes the class as
  its argument and sends it nothing; the metaclass's is that name and ` class`. The same holds for
  what else tells a class's identity and place: `isClass`, `isMeta`, `class`, `instanceSide`,
  `package`, `category` and `comment` are read without a message to the class (`Behavior isClass:`,
  `classOf:`, `packageOf:` and kin; the primitives `behaviorPackageOf`, `behaviorCategoryOf` and
  `behaviorCommentOf`). Saving or defining a class-side override of one of them, or of
  `superclass`, warns; what the application does with its own answers is its business (decision
  D6: never refused). Every other message the tools sent a class they still sent to it until
  slice WS-K44 (the next entry).
- A class whose class side overrides any other message of the reflective protocol is described,
  browsed, edited, saved, written to its file, removed, given a new version and recovered like any
  other (slice WS-K44; ADR-021 C.4 to C.6). A class-side `isValueClass ^ true` made `define_class`
  answer `refused` while the class was bound and `describe_class` raise; a class-side
  `addSelector:withMethod:` made `save_method` report a save that installed and wrote nothing;
  `superclass`, `subclasses`, `methodDictionary`, `compiledMethodAt:`, `instanceVariableNames`,
  `classVariableNames`, `instanceShape`, `privateBind` and kin misled the header, the classifier,
  the in-image compiler, the export or a definition likewise. The tools, the classifier, the
  change records and the journal, the files, the in-image compiler and the boot now read a class's
  state through `Behavior`'s class-side readers (`superclassOf:`, `subclassesOf:`,
  `methodDictionaryOf:`, `methodOf:at:`, `instanceVariableNamesOf:`, `isValueClass:` and kin) and
  change its code through its writers (`in:addSelector:withMethod:`, `in:removeSelector:`, a
  definition's `privateSealDefined:` and `privateBind:`, `privateIn:update:`), over two new
  primitives that run the kernel's own row on the class passed as an argument and send it nothing
  (`behaviorReadOf`, `behaviorModifyOf`); a change is still checked, announced and recorded once.
  A definition or a save of such an override warns that only the application's own code sees it.
  The tools compare classes and test them for nil by identity, so a class-side `=`, `hash`,
  `isNil`, `notNil`, `ifNil:`, `ifNotNil:`, `isKindOf:` or `isMemberOf:` misleads them neither.
  What still follows a class's own answers: SUnit's protocol in `run_tests` (`isAbstract`,
  `testSelectors`) and the rest of the object protocol (`printString`, `identityHash` …).
- `class_references` finds the code still bound to a removed class (slice WS-K43; ADR-021 C.6,
  §28.6.2, §28.6.6). A method compiled before `remove_class` keeps the removed class's binding,
  and a class defined again under the name has a binding of its own, so such methods kept
  referring to the old class while `class_references` of the new one answered none of them. They
  are now answered apart, under `retired` with `retiredTotal`, paged as the methods are, each with
  the removed class's `retiredVersion`, and a short text: saving the method again with its source
  rebinds it — nothing rebinds it by itself; the browser's Class references lists them after the
  methods, marked. The walk is a primitive's now (`methodsHoldingBindingsNamed`), which copies no
  method dictionary or literal frame: a few milliseconds where it took most of a second.
  `remove_class` answers how many methods keep the removed class (`retiredReferences`) and
  `define_class` of the name again warns with their count. A new version
  (`newVersion: true`) rebinds the name's binding in place, so the code compiled before it refers
  to the new version and is never retired.
- A package defined through `define_package` under a project is the application's at once
  (ADR-035 B.4; slice WS-K42): `image_info`'s `applicationPackages` names it and `run_tests`
  without a package runs its tests, in the front process's default selection and in the list it
  forwards to a workspace's evaluator, and `remove_package` takes it out again. Before, it joined
  them only at the next start. The sources writer's names, which every session asks, follow the
  definitions and removals through the tools, and a package of the project's that was removed is
  the application's again as soon as it is defined again, by the tools or an evaluation; while no
  package of that name exists, the tools' refusals for it read `kernel`.
- A start by hand after a crash (`manytalk mcp --project . < /dev/null`) no longer ends the
  recovered session before a reply carried its offer (slice WS-RJ2; WS-CC2's finding): such a stop
  keeps the session, and the next start recovers to the same unit and offers the same entries.

- A `manytalk serve` whose standard output's or standard error's reader went away still exits 141
  quietly (slice WS-K7), but only after the token files it had written are removed and, under
  `--project --mcp`, the project's lock released (slice WS-K38): at the serving line through the
  command's own return, and at any write to standard error — the MCP token's note, the `stopped`
  line — through a hook `output` runs once before such an exit. Before, it ended the process where
  it stood and left both.
- A `MessageNotUnderstood` reconstructed beyond a boundary — handled outside `Transaction atomic:`,
  or signalled by a failed future's `value` or answered by its `exception` — answers its
  `messageText`, `'Message not understood: foo'`, where it signalled a new `MessageNotUnderstood`
  (ADR-011's fix notes; slice WS-K39, a finding of WS-CC1). The escape schema omits the message and
  the receiver, and the description read the message's selector; the selector is now a field of
  the exception's own, declared in the schema, which `selector` answers in a reconstruction too.
  The other 71 schemas were checked: none reads an omitted field.
- The refusal of an owner-bound capability across a boundary names every owner-bound class —
  `Task`, `TaskScope`, `ScopedResult`, `ChildAuthority`, `ActorControl`, `SharedStorageControl`,
  `RegionControl`, `OwnedRegion`, `BorrowLease`, `AllocationLease` —, where it named four, not the
  `ActorControl` a capture was refused for (ADR-011's fix notes; slice WS-K39).
- Documents that the release no longer bore out (slice WS-K39, WS-CC1's findings): a process-owned
  result of a future signals a reconstructed `BoundaryViolation`, not `IndependentFailure`
  (getting started, section 8); a parallel callback's fresh `Array` reaches the invoker under its
  default allocation lease (example 8); a `once` rule `[ self new ]` with the inherited `new`
  suits no class, and the standard forms bound by hand in an application's class-side
  `initialize` fail the build's load step (getting started, section 4); a new version of a class with subclasses is still refused
  (the glossary); a class-side instance variable added is descriptor-changing (ADR-021 C.4's
  amendment); a literal's `copy` is the literal itself (compatibility row 2); `inspect` and
  `convert` take no `--project` (the command line).
- The MCP endpoint's `image_info` counts, in `changesLost`, a gap of the change records' feed that
  the same reply's `notWritten` reports — it built its information before the reply's settle and
  read 0 —, and a transcript text longer than the transcript tool's page of 10 000 characters is
  kept as several pieces, so that every page takes whole pieces and its tail, which the cursor
  passed unread, is read too (ADR-035 E.5, E.6; WS-MC1a's re-check; slice WS-MC1b).
- A settlement held at a scripted checkpoint resumes on the hold's release only (ADR-011 C.3's fix
  notes; slice WS-K28; 0.5.0's known limit). Any other wake could resume a publication held at
  `#escrowPublishBeforeAcceptance` or `#escrowPublished` before its release — under the parallel
  executor a wake left over for the producer's next park (under `--level0` the one a helper sends
  after its owner went on), under either executor a cancellation request —: from `#escrowPublished`
  the producer went on to settlement, and from `#escrowPublishBeforeAcceptance`, once the recipient
  had abandoned the endpoint, it completed without arriving at the hold again. The latter failed
  `ConformanceTransferTest>>testRecipientTerminatesWhileProducerInsidePublication` about one seed
  in 30 000 to 90 000 at 63 workers under `--level0`, in 0.4.0 and 0.5.0 alike. A program
  without a `ScheduleScript` runs as before.
- On macOS a heap made after another was dropped in the same process no longer makes its
  semispaces resident whole (the administrator's decision D130; ADR-032 D.8's amendment, ADR-007's
  note; slice WS-K30). They were the allocator's zeroed allocations, and macOS's allocator, once a
  page of a freed block was touched, handed the block to the next heap and cleared it in full; on
  macOS and Linux they are now fresh anonymous mappings (`mmap`, `munmap` behind `mt-platform`'s
  `Mapping`), backed as touched and returned when the heap is dropped, as is the loader's
  from-space; Windows is unchanged. Peak footprints on the release machine, before and after: a
  `run` that builds its image first and then opens a session with 1.5 to 2 GiB semispaces
  (`--heap-limit 1536M` to `2G`, or the default ceiling on a machine of 6 to 8 GiB) 4 235 and
  150 MiB, at the default ceiling 180 and 150 MiB; `test` with an image 65 and 53 MiB; a second
  default heap in one process 4 138 and 42 MiB resident; the heap's unit tests 44.7 and 2.6 GiB,
  `mt-conformance`'s `tx_grants` 63.6 and 1.6 GiB. The class table's 40 MiB block stays the
  allocator's and is cleared in a later heap (a departure: D130 approved the mappings for the
  semispaces alone). Linux's glibc mapped such blocks afresh already.
- `run_tests`' progress names the test that runs, never one that already ended (ADR-035 E.4; slice
  WS-K31). The workspace's evaluator wrote the count of tests done at a test's end and the next
  test's name only at that test's start, so a notification could pair the new count with the ended
  test's name and then name nothing else while the next test ran; it now writes the next test's
  name before the count, which the endpoint reads first. Under the parallel executor this failed
  `McpEndpointTest>>testRunTestsReportsEachOutcomeTheLimitProgressAndTheHygiene` in 3 of 6 runs,
  and later in 2 of 8, of `manytalk test --filter McpEndpointTest --parallel --level0` on the
  release machine.
- A process cancelled while it holds at a scripted checkpoint, or while it waits in `Checkpoint
  await:`, no longer stays listed there (ADR-011's fix notes "WS-K29"; the WS-K28 review's m1): the
  deadlock report named the wait it had left once its `ensure:` block waited elsewhere, the
  checkpoint's release woke it for nothing, and under the parallel executor a cancelled awaiter
  kept every later checkpoint pass on the checkpoint lock until somebody arrived at its name. An
  arrival at the same name from the `ensure:` block still holds until the release. The same for
  a scope's or a transactional operation's owner held at `#scopeJoinParked` whose join ends
  without arriving there again — its cancellation accepted, the scope settled; and a scope's join
  held there that a wake other than the release reaches stays held until the release, as a held
  settlement does since WS-K28.
- Three trusted primitives no longer write through a forged receiver (§28.2, §28.3, §4.13.3;
  slice WS-K33, found by the frozen code region's store audit, ADR-033 stage C, D133):
  `behaviorInstallMethod` and `behaviorRemoveSelector` refuse a receiver the class table does not
  record — an instance of a metaclass made by `basicNew` and filled through the barrier passed
  their shape check, and its method dictionary's `METHODS` array, a `CompiledMethod`, had a literal
  slot overwritten —, and every `RegionControl` primitive refuses a control the runtime did not
  make (a `RegionControl basicNew:` naming the caller's own region had its `FOOTPRINTS`, a
  `CompiledMethod`, receive the new registration in its arity slot). Each path has a test that
  failed before the fix (`crates/manytalk/tests/forged_receivers.rs`).
- A request body or a WebSocket payload is read in time proportional to its length (the re-check
  of slice WS-MC3, m8; slice WS-MC3b). `NetSocket >> fill:` copied the whole buffer again for every
  4 KiB chunk, so that a body cost the square of its length — 128 KB took 12 to 16 s, 1 MiB about
  12 minutes of its connection's task, on any route and without any token, since a body was read
  before the route answered. The buffer is now a `ByteBuffer` whose unconsumed bytes slide to its
  front or move into one twice as large, and a count longer than a chunk beyond them is read in
  chunks kept as they arrive and copied once when the last has, so that a read holds memory in
  proportion to what arrived, never to what a peer declared: on the release machine 128 KB is read
  in 0.08 s, 512 KiB in 0.28 s and 1 MiB in 0.55 s (release build, indicative). In every release
  since 0.1.0.
- The remaining trusted primitives that took a class, compiled code, a closure, a region or a
  capability by its class or shape take it by positive identity (§28.2, §28.3, §4.14.5; slice
  WS-K34, WS-K33's review and its sweep): a behavior only when the class table records it, compiled
  code, a closure's outer context and every runtime capability only when runtime-protected. Before
  it, a class forged by `basicNew` made what its `CLASS_VARIABLES` named read-only (`classSeal`),
  was bound and linked into `Object`'s subclasses (`classBind`), rewrote the real `Object class`'s
  package and declarations record (`classUpdate`), became a defined class's superclass
  (`classDefine`), instantiated `Boolean` (`basicNew`) and made `methodDictionary` and
  `classVariableNames` answer a `RegionControl`'s protected slots; a `SharedRegion basicNew:`
  naming a region's id allocated into it; a `CompiledMethod basicNew:` was installed unverified and
  a `BlockClosure basicNew:` over a `CompiledBlock basicNew:` ran unverified bytecodes; a
  `shallowCopy` of a closure given a forged outer context wrote a method's literal; and look-alike
  lease, task, cancellation, transfer-receiver, scope, shared-reference and actor handles returned,
  cancelled or claimed what their slots named. A method may name any primitive, so the behavior
  rows now refuse any receiver but a recorded class (`behaviorSuperclass` compiled into `Object`
  answered a real `RegionControl`'s region id). The review added three: a forged closure's
  `numArgs` and a `Context basicNew:`'s context rows answered what their slots named, and a
  `FailureDescription basicNew` reconstructed a `Boolean` (`failureReconstruct` now takes the
  encoder's descriptions and recorded `Exception` classes alone). Each path has a test that failed
  before the fix (`crates/manytalk/tests/forged_receivers.rs`). A closure is taken when its block
  and outer context are each the runtime's; that they are the pair it was made over is WS-K40's
  fix, below. WS-K33's fix commit cited §28.1; §28.2, the protected runtime objects, is the
  section.
- A closure is bound to the block, context and receiver the runtime made it over (§6.8.1, §6.8.4,
  §28.2; slice WS-K40, WS-K34's open m1): nothing stores into a `BlockClosure` on a program's
  behalf any more — `instVarAt:put:` and `basicAt:put:` signal `OwnershipError`, as for
  runtime-protected storage, the string builder and `exceptionSignal` fail into their methods, and
  no receiver-variable store reaches a closure, since a method is installed only in the class it
  was compiled for or a subclass of it (D141, under Changed) —, so `copy` and `shallowCopy` answer
  a closure over the same three.
  Before it a closure's copy given another context of its own process wrote that context's argument
  slots, which `Context >> tempAt:put:` refuses, returned from a live activation it was never given
  a block of, and given another method's block ended the run with a fatal error; a method compiled
  for another class and installed in `BlockClosure` wrote a closure's outer context, and one naming
  `exceptionSignal` made the signalling context a closure's outer one. A closure without the
  runtime's three slots (a `BlockClosure basicNew`, the copy of a closure `basicResize:` shrank) is
  refused instead of ending the run. No layout changes. In every release since 0.1.0.
- On Windows a heap whose ceiling, fixed size or reservation is under 4 MiB compacts again
  (ADR-034 A.9, C.4; slice WS-K35, found by slice WS-W1 on the administrator's Windows machine).
  Such a heap has no shadow pool (fewer than 128 buffers' words), and on the reservation arm the
  side tables made the pool's table of no elements as a reservation of no bytes, which the system
  refuses: no tables were made, and every collection that should have compacted copied (C.4's
  fallback), twelve of `mt-heap`'s tests failing there. A table of no elements now reserves
  nothing; macOS and Linux, whose empty table was an empty allocation, are unchanged.
- On Windows the project's lock names its holder again (ADR-035 C.3; slice WS-K35, found by
  slice WS-W1; WS-MC4's finding settled). `File::try_lock` is `LockFileEx` there, a mandatory lock
  that kept every other process from reading `build/mcp.lock`, so a second `manytalk mcp
  --project` or `serve --project --mcp` named "another process" and nobody could read the pid. The
  system's lock is now held on `build/mcp.held` beside it, and `mcp.lock` holds the pid unlocked,
  written by the holder alone; macOS and Linux keep the lock and the pid in `mcp.lock`.
- `serve`'s test of the MCP token's default file gives the server a scratch home on Windows too
  (`USERPROFILE` beside `HOME`, which `std::env::home_dir` reads there; slice WS-K35): it wrote the
  token into the real profile and left it.
- `SharedHeap` keeps its declared order in every build (ADR-032 A.1; slice WS-K37). Windows'
  measuring build `zeroed-semispaces` was the one build the compiler laid out, and with `placement`
  it put the allocation path's `active` and `threshold` at 264 and 272 bytes (280 and 288 under
  `--all-features`), past an acquire load's immediate offset on ARM64, in builds whose tests no
  gate runs; now at 96 and 104, the shipped builds unchanged. A.1's check is a constant assertion
  at the crate's level (slice WS-K41; WS-K37 had put it in the tests), so every build evaluates
  it, `cargo check` for Windows' targets on the Mac among them. The two failures
  recorded for the macOS build `placement` — that check, and a type error in
  `SharedHeap::placement_addresses` under `--all-features` — had gone with slice WS-FC1.
- `manytalk lint --project`'s `missing-class-comment` and `missing-package-comment` no longer cite
  `CONTRIBUTING.md`, which an application project does not have (slice WS-K41, WS-K39's finding):
  the message says what to write and nothing more. `lint <corpus-dir>` keeps the citation, the
  repository's rule for its corpus.

## [0.5.0] - 2026-11-21

ManyTalk 0.5 (ADR-034's build, the engine plan's step RC): sliding compaction — a full collection
compacts the heap in place where its copy would not fit under the ceiling, so that `--heap-limit`
holds a live set up to about 98 % of itself where 0.4 held half — beside 0.4's parallel copy, which
the heap keeps wherever the copy fits; on Windows the ceiling bounds the commit charge too; the
collector's settings changed at run time, the System reporter and the browser's pane menus, and
application projects; the language and Level 0's two forms as in 0.4. For macOS on Apple Silicon and
Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.4. Built with
rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the archives
`manytalk-0.5.0-macos-arm64.tar.gz` and `manytalk-0.5.0-windows-x86_64.zip`, which replace 0.4.0's
as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/` and the documents, each with its SHA-256 beside it. The release gate over 1000
seeds passed every step on the release machine, and on the administrator's Windows machine every
step but one seed of stage 7's soak (a scripted test's checkpoint passed by a leftover wake, below;
WS-K28, D128), once slice WS-K27 had fixed three stale checks of the tools and tests; ADR-034
accepted as built (the administrator's decision D129).

### Added

- **Sliding compaction** (ADR-034 A; the administrator's decisions D102 and D104). A full collection
  may compact the heap in place instead of copying it: a parallel mark into a bitmap of live words
  on the copy's threads, new addresses from prefix sums over regions and blocks (side tables of
  2.2 % of the carved words, no forwarding word), and the regions slid in the order their waits
  allow, every reference rewritten in the same pass. It stops the world as the copy does, adds no
  barrier, and lays the heap out the same at any thread count, so that a seed's collections still
  repeat under the reference executor; an image's save still copies.
  `--gc-compact never|auto|always` (`MANYTALK_GC_COMPACT` when the option is absent) chooses for
  `run`, `test`, `serve` and `verify --fixpoint`: `auto`, the default (below), `never` the copy
  alone, as in 0.4, and `always` a compaction at every full and requested collection.
- `RuntimeDiagnostics collectGarbageCompacting`, a requested collection that compacts and gives
  memory back — for an application about to go idle — whatever `--gc-compact` says but `never`,
  where it copies (the administrator's decision D117 keeps the name); and
  `RuntimeDiagnostics compactions`, the compactions' record: their count, the last and the longest
  pause, the words live and moved, the dense prefix, the threads, the setting, the switches and the
  side tables' words (ADR-034 B.4).
- **The collector's settings at run time** (ADR-032 B, D.4 and ADR-034 B.1 as amended; the
  administrator's decision D120): `RuntimeDiagnostics copyThreads:` sets the copy threads, at most
  the processors the process may use less one, and `compactionSetting:` the compaction's setting,
  `never` only where the heap holds what `never` from the start would; `RuntimeDiagnostics heap` and
  `seed` read the heap and the session's seed. Any code of the image may call them, as VisualWorks'
  `ObjectMemory` settings are open; `SECURITY.md` says what that allows.
- **The System reporter**, a view of the web tools (slice WS-E10.2): the options the session runs
  with, the heap now, the count-up's result and the counts (`diag.system`), the buttons **Collect
  garbage** and **Collect garbage, compacting**, and the copy threads and the compaction's setting
  changed while the session runs (`system.set`).
- **The browser's pane menus** (slice WS-E10.1): every list has a menu, its ▾ button or its context
  menu, holding the tool bars' former buttons, an entry that does not apply shown disabled; Find
  class (a prefix, capitals as `OC`, or a substring), Class references, the classes' Flat/Hierarchy
  switch, and New and Remove protocol, an empty protocol kept in the tab.
- **Application projects** (ADR-035 B; the administrator's decisions D119 and D121): a directory
  with a `project.st` (`Project { #name : 'Shapes', #sources : 'src' }`) whose packages build over
  the kernel's corpus; `--project <dir>` and `--kernel <dir>` for `build`, `verify`, `run`, `test`,
  `serve` and `lint`, and `build` and `verify` over several roots; the image `build/<name>.mtimage`,
  every build's image written atomically; the kernel booted alone and the application's methods,
  facilities and class-side `initialize` loaded after it in ordinary processes. An application's
  extension of a kernel class adds only selectors the class does not understand (D121), and under
  `serve --project` the browser writes back the application's packages alone, every change of the
  kernel's code refused before effect. The example project is `examples/shapes`.
- **[The command line](docs/cli.md)**, a page of its own (the administrator, 2026-11-19): every
  `manytalk` command, the runtime options with their values, defaults, environment variables and
  references, each command's own options, the variables the shipped binary and the measuring and
  test builds read, the features, the exit statuses and the diagnostics that report the options in
  effect; `tools/cli_doc_check.py`, run by `scripts/check.sh`, fails when the page and the sources
  part.
- **The MCP endpoint, in the image and not yet reachable** (ADR-035 C, D.5, E, J.9; the
  administrator's decisions D119 and D122): the corpus package `Mcp-Server`, a JSON-RPC 2.0 handler
  over `Json` for both eras of MCP, with 27 tools over `ToolSession`, the resources, the
  instructions, workspaces as durable tool sessions, and the change journal's seam,
  `ChangeJournal record:`, a no-op for now. No carrier runs it in this release: standard input and
  output (`manytalk mcp`) and HTTP come with the MCP release, which follows this one (D119).
- **The store site** (ADR-033 B; the administrator's decision D101; slice WS-Z0): every store of an
  oop slot passes one function, `SharedHeap::store_site`, the contract a young zone or a concurrent
  marker would fill and the JIT takes, shipped as a no-op, the shipped machine code unchanged. The
  test build `barrier-verify` checks at every collection that no store bypassed it, and
  `scripts/check.sh` runs the image suite under it.
- **The sliding compaction's checks**, in the release gate's step 1d and in `scripts/check.sh`
  (ADR-034 E.4): with every collection compacting (`--gc-compact always`), GC stress under both
  executors, the comparison of every collection over the suite and the fixpoint with the
  never-shipped oracle's, and C.3's determinism test under the heap rule and a fixed heap, under
  both Level 0 forms; in the test builds the heap verifier after every compaction and a serial slide
  of its own as the layout's oracle.
- The readings, numbers only, in `crates/mt-conformance/benches/RESULTS.md` (ADR-034 E, ADR-033 D;
  nothing of them ships): the compaction against the copy on the release machine and on the
  administrator's x86-64 Windows and Linux machines — per counted sample and setting, under the
  default ceiling and under ceilings of 1.25 to 3 times a sample's peak live words, the pause per
  live MiB from 10 MiB to 1 GiB at 1 to 127 threads, the switch and the return, Windows' arm; and
  for zoning what young and old zones would copy and record and the store barrier's costs on arm64
  and x86-64 (`spikes/gc-barrier`). The measuring builds `gc-log` (each collection's method, a
  compaction's phases, its chains and its words moved), `compact-regions` and `worker-groups`
  (below) never ship.
- The §34.4 baseline of 0.5.0 (slice WS-P11), measuring only, in
  `crates/mt-conformance/benches/RESULTS.md`'s section "ManyTalk 0.5: the §34.4 baseline (release
  candidate d8f129a0)", the one `tools/baseline_check.py` reads: every category with the flag off on
  the release candidate over two code layouts, written L0 (L1), the criteria binding L0, 0.4.0's
  numbers beside them. The release gate's three checks cold at L0: 9.90× for 10 µs bodies on 15
  workers, 8.87× for 100 µs bodies inside one transaction and 6.12× for 10 µs bodies inside one
  transaction, against 8×, 7× and 5× (10.09×, 8.92× and 6.01× at L1, reported and not checked;
  11.05×, 9.17× and 6.15× warm).
- The design records since 0.4.0: ADR-035, Claude Code sessions with a running image, Proposed, its
  questions decided (D119, D122); ADR-033's and ADR-034's amendments by their slices.

### Changed

- **`--gc-compact auto` is the default** (ADR-034 B, C; the administrator's decisions D104, D113 and
  D116): a full collection compacts where its copy would not fit under the ceiling, and the heap
  rule's threshold may reach the ceiling less the side tables, about 0.98 of it. So `--heap-limit`
  holds a live set up to about 98 % of itself where the copy held half, and a heap whose live words
  lie between a quarter and half of the ceiling compacts at twice its live words where the copy
  collected ever more often. While the threshold stays within half the ceiling less a few MiB the
  heap copies and keeps its pages as in 0.4 — every counted sample at the default ceiling does —;
  past it the idle semispace's pages are given back, and once the live words fall back the heap
  copies again. A ceiling is refused only below the image and its side tables, about 1.02 times the
  image, where 0.4 needed twice the image; `--heap-fixed` copies under `auto`, and under `always`
  holds about 1.02 times its size instead of twice.
- **On Windows the ceiling bounds the commit charge too** (ADR-034 C.6, ADR-024 B.6; the
  administrator's decisions D124 and D125). Windows charges every page the heap commits, touched or
  not: under `--gc-compact never` at `--heap-limit 1G` with a thousand attempts open 0.4 committed
  2.1 GiB with about 200 MiB touched, 0.5 about 1.1 GiB. A pause whose charge would pass the ceiling
  gives back the excess alone, the pages never touched first, and a pause within it gives nothing
  back; a copy commits its to-space ahead only within the room the ceiling leaves and past it on
  demand, so that it passes the ceiling by at most the words it copies and a 16 MiB step, a refusal
  there ending the process inside the copy. The side tables are reservations of their own, committed
  ahead of a compaction's mark and decommitted when the heap gives them back, and under `auto` with
  a ceiling a copy the system refuses to commit compacts instead of ending the process (ADR-034 A.9,
  C.4). Nothing changes on macOS and Linux, nor under `--heap-fixed`.
- **`--zeroed-semispaces` holds half the ceiling a semispace** (the administrator's decisions D125
  and D126): its commit is the ceiling's, 2 GiB at most, where it was 4.3 GiB, with the side tables'
  1.1 % of the ceiling above it once the heap has compacted; the live set it holds stays below half
  the ceiling, and a ceiling below twice the image is refused.
- **Windows' workers** (the administrator's decision D123; ADR-024's section "Windows' processor
  groups for the workers", slice WS-N5): the parallel executor's default stays one processor group's
  processors less one, 63 on two groups of 64, and Windows places the workers at every count,
  `--workers` 65 and more included. In WS-N5's readings Windows spread the default over both groups
  itself and no spread by rule was faster; the measuring build `worker-groups` keeps one for later
  readings.
- **Options that change nothing are usage errors**, exit status 2 (ADR-011 A's amendment; slice
  WS-K25): a runtime option before `build`, `inspect`, `convert` or `lint`, or given to `verify`
  without `--fixpoint`; `--seeds` or `--timeout` given to `run`, `serve` or `verify --fixpoint`;
  `test -o <file>` without `--coverage`. Each message names the option and where it applies.
- The staged-conformance statement is ManyTalk 0.5's, its scope 0.4's: `StagedConformance current`
  answers the version `'0.5.0'`.
- `scripts/check.sh` and the release gate run their checks side by side, the same checks with the
  same flags (slice WS-K22): `check.sh`'s test binaries within three quarters of the memory beside
  its clippy runs and Python checks; the gate's short steps first, the three stage gates' runs and
  step 1d side by side, then their judging in order. The stage soaks keep 1000 seeds (the
  administrator's decision D112).
- The documents' history moved out of the way (the administrator, 2026-11-17): the entries of this
  file before 0.4.0 are compressed, each release's tag holding its full entry; `docs/roadmap.md`
  states where things stand and what comes next, and the decision log is `docs/decisions.md` (slice
  WS-K20).

### Removed

- Support for 0.4.x: only the current series, 0.5.x, is supported (the administrator's decision
  D45).

### Fixed

- A member of a sequential lending inside a transaction always starts as the head (ADR-020 H.5, C.3,
  J.2; slice WS-K23). A driver could claim a member between its predecessor's establishment and the
  move of the family's frontier, and start it as a candidate that read past its predecessor's write
  and was re-executed. The commit was right, but
  `TransactionLocalGrantTest>>testASequentialLendingInsideATransaction` counted one grant too many
  about one seed in 5 000 to 10 000 under the parallel executor at 15 workers, since 0.1.0.
- A request that fitted after the collection its worker led could be out of memory —
  `ResourceExhausted` under a lease, the fatal error in plain code — under several workers near a
  bound, the released workers' TLAB refills taking the room first: the request is now carved inside
  the round it led (ADR-032 E.8 as amended; slice WS-RC2).
- One attempt's large graph no longer pauses longer the more copy threads collect it (ADR-032 A.4 as
  amended; slice WS-R1P.10; 0.4.0's known limit): with helpers the copy claims a scan item's
  labelled objects in a batch, one compare-and-swap for as many as fit, where every object took one
  on its label's one chunk word. Inside its attempt G.2's graph of 128 MiB pauses 5.19 ms at 15 copy
  threads on the release machine, where 0.4.0 paused 375 ms, and 4.6 ms at 63 on the administrator's
  x86-64 Windows machine, where 0.4.0 paused 53 ms; one thread's layout is 0.4.0's byte for byte.
- `Level0Case>>assertResolvedIn:`, the order check of `Level0OperandTest` and the barrier rows, and
  under `--level0=broad` `seg14` and `Level0BarrierTest`'s row 10 look for the resolution after the
  region's first issue: an attempt a rewind abandoned still passes `#level0Resolving` until its
  shell is back (ADR-022 C.7, C.8; slices WS-K19 and WS-K21), which failed
  `testAReturnIsResolvedFirst` one seed in 1000 in 0.4.0's Windows gate (its known limit). The
  runtime is unchanged.
- Tests that could fail while the runtime is right, each made robust with its property unchanged
  (slice WS-K21): three of `mt-heap`'s unit tests under `--release`, the property suite's heaps
  (128 MiB semispaces, so that it peaks at 5.5 GB instead of 76.6 GB under cargo's 16 test threads),
  and `withoutLevelZeroDo:`'s test, which takes its window again until one counts no candidacy.

### Specification

- None consumed since 0.4.0; the specification and the matrix's 311 rows are 0.4.0's. Pending as
  then: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **Where the heap compacts, its pauses are longer than a copy's** (ADR-034's consequences;
  `RESULTS.md`, "Sliding compaction: the release machine's readings" and "Sliding compaction on
  x86-64"). At the same collection points a compaction paused 2.0 to 2.9 times the copy at the
  count-up's threads on the release machine (the 1 GiB churn 125 ms against 63 on 15 workers) and
  about 1.6 times at one thread; on the administrator's Linux machine 1.3 to 1.6 times at 15 threads
  and 1.0 to 1.35 from 63, and on the administrator's Windows machine, whose copy runs about twice
  the Linux machine's rate, 1.6 to 3.0 times from 32 threads. Rung 11's small heaps compact in 5 to
  7 ms. At the default ceiling no counted sample compacts. Under a ceiling that holds a large heap
  between a quarter and half of it the heap pays one longer pause rather than more collections (the
  1 GiB churn under three times its peak live words: 193 ms, where 0.4's copy paused 55; D116), and
  below about twice the live words, where 0.4 could not run, memory is paid with pause: reported,
  not counted against the administrator's 50 ms and 5 % (ADR-034 question 6; D104).
- **A heap that slides nearly whole waits in one long chain** (ADR-034 A.4; WS-P10.2's finding, not
  looked into, D75): where nearly every word of a large live set moves — the `switch` row's
  compactions of 42 to 73 M words on the x86-64 machines — the regions wait on each other in chains
  of up to 35 402 regions, and the slide runs near one thread's rate, up to 159 to 282 ms on 8 to 16
  threads (0.33 to 0.56 ms per live MiB, where the `compact` row's shorter chains slide at 0.05 to
  0.09).
- **Windows gives pages back slowly** (WS-P10.2's finding): on the administrator's Windows machine
  the switch's decommit of the idle semispace, 45 to 59 M words, takes 16.5 to 30.6 ms of its 21 to
  42 ms pause, and the give-back after the live words drop 26 to 35 ms — about 1.5 times the Linux
  machine's time a word and several times the release machine's (1.5 to 2.9 ms for 50 to
  67 M words). The commit cap's give-backs pay that rate inside their pauses.
- **A copy chunk for every open attempt's label** (ADR-032 A.4; WS-RC4's finding): each label open
  at a collection gets a copy chunk of its own, 512 KiB at a 1 GiB ceiling, so a thousand open
  attempts carve about 500 MiB for 28 MiB live. That carve is the copy's worst case, which makes
  `auto` compact where the copy would fit (at 256M seven collections of seven, at 1G three of seven;
  D118), and on Windows it is what the commit cap gives back. A smaller first chunk for a label
  would shrink all three; not built.
- **On Windows the commit charge may still pass the ceiling** (ADR-034 C.6): inside a copy by at
  most the words it copies and a 16 MiB step, within it again by that pause's end; inside a
  compaction that `auto` chose without a switch by the side tables' share, up to about 2.2 % of the
  carved words, beside the idle semispace's commit; and through side tables held across a capped
  copy. Under `--zeroed-semispaces` the side tables lie above the ceiling's commit once the heap has
  compacted, about 1.1 % of it (D126).
- **Every collection stops the world**, its pause growing with the live heap: a copy of 1 GiB at the
  cores less one paused 18 to 44 ms on the machines read, a compaction longer (above). Zoning by age
  and by provenance (ADR-033) is designed, its prototypes — an image zone, then tenuring — built and
  read on a branch that never merges, and not built: the administrator decides its build on those
  readings (D114). The concurrent collector stays parked (D93).
- **The count-up's choice on large heaps** (D108, D109). Its knee, read on a copy of some tens of
  MiB, stops mostly at 8 threads on the release machine, at 8 or 16 on the administrator's Windows
  machine and at 8, 16 or 32 on the administrator's Linux machine, where a heap of a GiB copies
  faster with more: rung 10's churn over 1 GiB live failed the 50 ms pause at the default in 0.4.0's
  readings (74.52, 96.43 and 84.29 ms) and passed at the cores less one (44.31, 18.83 and 26.85 ms
  under the reference executor). From about half a GiB live give `--gc-threads` the cores less one
  (15 on the release machine, 63 on a 64-core Threadripper; `MANYTALK_GC_THREADS` alike): an advice
  from three machines' readings, not a default. A start on a busy machine counts up short and keeps
  that count for the session: give `--gc-threads` there too (D107). The probe of more threads on a
  session's own collections is not shipped (D109).
- **The count-up's cost**: every start of `run`, `test`, `serve` and `verify --fixpoint` pays about
  11 ms on the release machine and 27 and 34 ms on the administrator's Windows and Linux machines,
  and holds 3.5, 50 and 57 MiB more before the image loads; `--gc-threads` skips it.
- **Waiting workers beside the copy.** On the administrator's Linux machine a collection with 127 −
  k stopped workers waiting beside k copy threads paused 11 to 46 % longer than with none, on the
  administrator's Windows machine 0 to 13 % at 63 workers: a reading, nothing built for it, and
  nothing ships for Linux.
- **Memory.** A session's heap may grow to its ceiling, a quarter of physical memory by default,
  before an allocation fails; `--heap-limit` bounds it. The reference executor, the default of `run`
  and `test`, sizes its heap for one thread's pause (κ, ADR-032 E.7), so it holds more than the
  parallel executor for the same program: with 512 MiB live its collection threshold read 3 766 MiB
  on the release machine, against 1 149 to 1 378 MiB on 15 workers (0.4.0's readings).
- **What 0.5 leaves out** (the staged-conformance statement, `docs/conformance.md`), as 0.4, each
  refused before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`.
- **An application project overrides nothing of the kernel** (D119, question 4; D121): an extension
  adds only selectors its kernel class does not understand, and a project's class or global named
  like a kernel global is refused, until parcels give overrides a home.
- **What broader Level 0 does not gain**, as in 0.4: loops and collections, since a block the
  compilers do not inline ends the chain where it is created and a speculative result lives only on
  the stack of the method that sent it; work inside a transaction, where nothing speculates; a send
  whose method reads storage the continuation may write, or borrowed storage (ADR-028 G.4). The
  levers that would open them were studied and not built (D81). Its gain is on several independent
  pure sends separated by stores inside one method, 3.05× for four and 4.84× for eight of 100 µs on
  15 workers, as measured for 0.3; Level 0 needs workers, and under the reference executor it gains
  nothing.
- **What Level 0 costs with nothing to speculate.** `--level0`'s idle cost on the dispatch-bound
  `Plain` loop reads +2.98 % on the release candidate, the median of five placements (+2.46 to
  +4.29 %; 0.4.0 +3.29 %), against ADR-022 G.5's limit of 2 %, which no longer binds a release
  (D82), and `--level0=broad`'s `idle-broad` row on the `Plain` loop reads −0.61 to +0.28 % of
  `restricted`'s over three sizes and two layouts (0.4.0 −4.00 to +0.13 %); read again in the
  tuning after the collector and the JIT (D82).
- **The flag-off rows against 0.4.0's.** Of the baseline's 537 values beside 0.4.0's, 184 lie
  beyond 0.4.0's range, 61 of them by 3 % or more (38 up and 23 down), against 94 and 14 that
  0.4.0's own two runs on the same binaries put beyond each other's; each is named in
  `crates/mt-conformance/benches/RESULTS.md`, among them the collector's root-set pauses at the
  base, 8 to 14 % longer, named beside the image's 8 % growth, and the members inside a
  transaction, faster.
- The chain's bounds: at most eight segments, 4 096 entries of its logs and 65 536 of its owner's
  steps while it holds a buffered write. No workload measured reached the entries; the bounds are
  constants of the runtime, not options.
- **A scripted checkpoint can be passed by a leftover wake-up** (D128; slice WS-K28's finding):
  under `--parallel --level0`, a process that a test's `ScheduleScript` holds at a checkpoint can be
  resumed by a wake left over from its earlier park and run past the hold. The conformance test
  `ConformanceTransferTest>>testRecipientTerminatesWhileProducerInsidePublication` then fails with
  "Assertion failed", about once in 30 000 to 90 000 seeds at 63 workers and more often with fewer;
  it failed seed 701 of the Windows gate's stage-7 soak. Only tests that install a `ScheduleScript`
  can see it, programs never; 0.4.0 has it too. The fix follows 0.5.0.
- On Windows a write blocked on a peer that stopped reading ends at its send timeout, at most 30 s,
  not at a close; the x86_64 archive under ARM64 Windows' emulation is not supported.
- The tag budget: about 1.3 hours of allocating parallel callbacks on 15 workers without a full
  collection exhausts it, where such a workload collects about every half second.
- Weak structures hold every entry strongly in class-side state and globals, shared regions, lent
  storage and while their owner is inside a transaction; nothing is finalized.
- The browser's edits live in the running image unless `serve --sources-dir` writes them back; a new
  version of a class with subclasses is refused (D37, question 12); an actor an earlier evaluation
  of a browser session spawned is listed but can be closed only by that evaluation or by itself
  (ADR-017 E.2; D50).
- The archives are unsigned, the macOS one not notarised (Gatekeeper; D37, question 15) and the
  Windows one subject to SmartScreen and Smart App Control (D52): the README says what to do.
- `SECURITY.md`'s known limits: whoever holds the session token controls the image; an authenticated
  user can spawn tasks and actors until the ledger and the actor table are full; an actor something
  still reaches, a busy actor and two actors in a request cycle stay; any code of the image may
  change the collector's settings at run time (D120); no TLS.
- The regression check of 10 µs bodies inside one transaction is checked at 5× on the release
  machine, 6.12× cold on the release candidate (6.01× at L1); the administrator's 8× target is
  closed (D46).

## [0.4.0] - 2026-11-17

ManyTalk 0.4 (ADR-032's build, the engine plan's step R1P): the parallel copying collector, with the
language, the tools and Level 0's two forms as in 0.3; for macOS on Apple Silicon and Windows 11 on
x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.3. The archives
`manytalk-0.4.0-macos-arm64.tar.gz` and `manytalk-0.4.0-windows-x86_64.zip` replaced 0.3.0's (D45).
ADR-031 and ADR-032 were accepted as built (the administrator's decision D111).

### Added

- **The parallel copying collector** (ADR-032 A to C; D93, D94): every collection still stops the
  world, and its copy is made by the stopped workers and the heap's copy threads together, under
  either executor and on both platforms, the program paying no barrier. Against the administrator's
  50 ms and 5 % (D92) the default passed every counted sample but one on three machines; the churn
  over 512 MiB live paused 32.87 ms a collection on the release machine, where 0.3 paused 232.67 ms.
- **The count-up at every start** (ADR-032 D.3 to D.8; D94 to D98), choosing the copy threads per
  collection, about 11 ms of a start on the release machine; `--gc-threads` and `--gc-placement` its
  overrides, `RuntimeDiagnostics copyThreads` its record. **The heap rule** (E; D92, D94): pauses
  near 2.5 % of the time under a ceiling of a quarter of physical memory, `--heap-limit` the ceiling
  and `--heap-fixed` the hold. `mt-platform`'s foreign functions on macOS and Linux (D.8).
- The collector's checks as the release gate's step 1d; the collector's evidence round in
  `RESULTS.md` (ADR-030, ADR-030A, ADR-031; D82 to D93), which parked the concurrent collector; the
  §34.4 baseline of 0.4.0 over two code layouts, D39's checks 9.66×, 8.84× and 5.27× cold (D110).
- The Level 0 levers' study, closed without building (ADR-029; D78 to D81); ADR-033 (zoning) and
  ADR-034 (sliding compaction) Proposed, and `docs/engine-plan.md`, the collector before the JIT
  (D82).

### Changed

- The reference executor copies with threads too, a collection falling at the same point of a run
  at any thread count, so a seed repeats (ADR-032 C); under either Level 0 form it copies at one
  thread. `RuntimeDiagnostics levelZero`'s record has 30 fields (ADR-029 K row 10).

### Removed

- The serial copy as a shipped path, kept for the tests and the oracle build (ADR-032 A.2); support
  for 0.3.x (D45).

### Fixed

- A frame's stack slots no longer kept its temporaries' old values alive once the frame was
  materialised into a `Context` (ADR-032 F item 1); four tests' assumptions (WS-K16, ADR-029 K row
  7, two of `Level0ProgressTest`'s), the runtime unchanged.

### Known limits

- One broad Level 0 test's ordering check failed one seed of 1000 in the Windows gate, the test's
  assumption (D111); fixed in 0.5.0 (WS-K19). The limits that still hold are in 0.5.0's entry.

The release's full entry is in its tag: `git show v0.4.0:CHANGELOG.md`.

## [0.3.0] - 2026-11-10

ManyTalk 0.3 (milestone M9; ADR-028): the reference language and restricted Level 0 behind
`--level0` as in 0.2, and broader Level 0 (specification stage 8) behind `--level0=broad`, off by
default (D74, D76); for macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10 as in 0.2. The archives `manytalk-0.3.0-macos-arm64.tar.gz` and
`manytalk-0.3.0-windows-x86_64.zip` replaced 0.2.2's (D45).

### Added

- **Broader Level 0**: while a method's pure sends run ahead on helper workers, the method runs on
  past its stores as a chain of at most eight segments, validated whole at an observation or a
  barrier, then released in issue order, or the first segment that can no longer be justified
  recovered and run again inline (§23.7, §24, §26); on 15 workers 3.05× for four and 4.84× for
  eight independent pure sends of 100 µs separated by stores. A predictor for segments learns by
  site (ADR-028 J.4).
- The stage-8 gate, `scripts/stage8-gate.sh`, the release gate's step 1c; the §34.4 baseline of
  0.3.0 over two code layouts, D39's checks 9.40×, 8.43× and 5.35× cold.

### Changed

- The interpreter's `step` has one outcome fewer in every mode's dispatch (D76): the `Plain` loop
  1.48 % faster with the flag off.

### Known limits

- `--level0`'s idle cost, about 3 % against ADR-022 G.5's 2 %, was accepted for 0.3.0 alone (D76,
  D77); 0.4.0 reads +3.29 %, to be read again in the tuning after the collector and the JIT (D82).
  The limits that still hold are in 0.5.0's entry.

The release's full entry is in its tag: `git show v0.3.0:CHANGELOG.md`.

## [0.2.2] - 2026-11-07

ManyTalk 0.2.2, a patch release of 0.2 at the end of the round "the levers' follow-ups" (ADR-027;
D69): the language, the tools and the formats as in 0.2.1 (image format 1, bytecode 2, runtime
layout 10), for macOS on Apple Silicon and Windows 11 on x86_64. Thin and fat LTO were measured on
both machines and not kept. The archives `manytalk-0.2.2-macos-arm64.tar.gz` and
`manytalk-0.2.2-windows-x86_64.zip` replaced 0.2.1's.

### Added

- `--zeroed-semispaces`, a run-time option of the Windows build, off by default: both semispaces
  committed at once, about 4 GiB per process (D62, D69).
- The §34.4 baseline of 0.2.2 over two code layouts: D39's checks 10.02×, 8.75× and 5.51× cold.

### Changed

- On Windows alone the heap's access path: a semispace's reservation lends the words below its bump
  pointer, so that a word access no longer calls into the platform crate; on the administrator's
  Windows machine the interpreter's loops at 0.726 and 0.723 of the round's base at two code
  layouts, the reference suite at 0.794 and 0.793. The release machine's code is unchanged.

The release's full entry is in its tag: `git show v0.2.2:CHANGELOG.md`.

## [0.2.1] - 2026-11-06

ManyTalk 0.2.1, a patch release of 0.2 at the end of the round "the platform levers" (ADR-026;
D62), after the platform study (ADR-025, measuring only): the language, the tools and the formats
as in 0.2.0 (image format 1, bytecode 2, runtime layout 10), for macOS on Apple Silicon and Windows
11 on x86_64. Two of the round's five levers are kept; the heap's access path (D65), the segment
heap and a larger method cache were measured and not kept. The archives
`manytalk-0.2.1-macos-arm64.tar.gz` and `manytalk-0.2.1-windows-x86_64.zip` replaced 0.2.0's.

### Added

- The platform study's kit, `tools/platform_study.py` and the bench `platform_costs`, and its
  readings on the release machine and the administrator's Windows and Linux machines, with the
  placement follow-up, in `crates/mt-conformance/benches/RESULTS.md` (data, not checks).
- The §34.4 baseline of 0.2.1, for the first time over two code layouts: D39's checks 9.76×, 8.72×
  and 5.52× cold.

### Changed

- The release build in one codegen unit (D64): the interpreter's loops at 0.956 and 0.927 of the
  round's base at the release machine's two code layouts, a clean build about 2.1 times as long;
  development's optimised commands build with `--profile optimised`.
- On Windows a timer thread ends the monotonic clock's sleeps (D62): `SystemClock sleepMillis: 1`
  lasts about 2 ms in place of the system's 15.6 ms tick.

The release's full entry is in its tag: `git show v0.2.1:CHANGELOG.md`.

## [0.2.0] - 2026-11-02

ManyTalk 0.2 (milestone M8; ADR-022 to ADR-024): the reference language as in 0.1, and restricted
Level 0 (specification stage 7) behind `--level0`, off by default (D49); for macOS on Apple Silicon
and, new, Windows 11 on x86_64. Runtime layout version 10, so an image of 0.1 is rebuilt; image
format 1 and bytecode 2. The archives `manytalk-0.2.0-macos-arm64.tar.gz` and
`manytalk-0.2.0-windows-x86_64.zip`.

### Added

- **Restricted Level 0**: a send of a pure method may run ahead on another worker as a speculative
  attempt, its result waited for where it is first used; an attempt reads only immutable data and
  what it allocated, anything else dropping it before any effect and the send running again in its
  place (§21.4). The stage-7 gate, `scripts/stage7-gate.sh`, checks it against the reference
  executor; on 15 workers four and eight independent pure sends of 100 µs ran 3.1× and 5.1× faster.
- **Weak references** (ADR-023): `WeakArray`, `WeakIdentitySet`, `WeakIdentityKeyDictionary` and
  `Ephemeron`; the symbol table drops the Symbols nothing uses, and an idle actor nothing reaches
  is reclaimed.
- **The Windows version** (ADR-024; D52): `manytalk.exe`, Windows' system calls behind safe
  wrappers in the crate `mt-platform`.
- Durable browser sessions (D42), Implementors and Senders, the Workers column (D43) and the tools
  0.1 left out; a literal `under:` plan built once; retired region tags issued again.

### Known limits

- Broader Level 0 was left out (in 0.3.0), and a short sleep on Windows lasted the system's 15.6 ms
  tick (resolved in 0.2.1). The limits that still hold are in 0.5.0's entry.

The release's full entry is in its tag: `git show v0.2.0:CHANGELOG.md`.

## [0.1.0] - 2026-10-28

ManyTalk 0.1 (milestones M0 to M7; ADR-001 to ADR-021), the first outcome of the mission
statement: a Smalltalk image corpus and a VM for macOS on Apple Silicon, the reference language of
the Foundation Specification, stages 1 to 6 under both executors, Level 0 disabled; bytecode 2 and
runtime layout 9. The archive: `manytalk-0.1.0-macos-arm64.tar.gz`.

### Added

- M0 to M6 (2026-10-17 to 2026-10-23), stages 1 to 6: the corpus compiled by the Rust compiler
  into an image, the interpreter and process-owned regions behind the access barrier (M1); the
  seeded reference executor and the parallel executor, futures, tasks and shared storage (M2);
  actors (M3); structured execution with grants, borrows and allocation leases (M4); transactions
  (M5); closed parallel transactions (M6).
- M7: the in-image compiler at the bootstrap fixpoint (`manytalk verify --fixpoint`), code
  modification through `PackageManager`, the editing browser, the staged-conformance statement and
  the release gate, `scripts/release-gate.sh`, its three checks at 10.26×, 8.81× and 5.72× on the
  release tree.

### Known limits

- Restricted Level 0 and the Windows version came in 0.2.0, broader Level 0 in 0.3.0; 0.2.0 also
  built the tools cut to 0.1.x, a literal plan built once, the region tags' reissue and a cheaper
  member of a large structured operation, and closed the administrator's 8× target (D46). The limits
  that still hold are in 0.5.0's entry.

The release's full entry is in its tag: `git show v0.1.0:CHANGELOG.md`.
