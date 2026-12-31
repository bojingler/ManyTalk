# 10. The web tools and the code-modification path

**Modules:** `web` · `claude-code` · `corpus/Web-Server` · `corpus/Web-Tools` ·
`corpus/Mcp-Server` · `corpus/System/ChangeJournal*.st` · `corpus/System/CodeRegistry*.st` ·
`corpus/System/CodeDependent.class.st` · `crates/manytalk/src/serve.rs` ·
`crates/manytalk/src/mcp.rs` · `crates/manytalk/src/channel.rs` · `crates/manytalk/src/journal.rs` ·
`crates/manytalk/src/journal` · `crates/manytalk/src/supervisor.rs` ·
`crates/manytalk/src/takeover.rs` · `crates/manytalk/src/sources.rs` ·
`crates/manytalk/src/token_holders.rs` · `crates/manytalk/src/project.rs` ·
`crates/mt-net/src/admission.rs` · `crates/mt-net/src/handshake.rs` ·
`crates/mt-net/src/sources.rs` · `tools/plugin_check.py` ·
`claude-code/plugins/*/skills/*/SKILL.md` · `claude-code/plugins/*/commands/*.md` ·
`corpus/System/PackageManager.class.st` · `corpus/System/RuntimeDiagnostics.class.st`

The image serves its own development tools (decision D4): `manytalk serve` drives an in-image HTTP
and WebSocket server, a page in the browser speaks JSON to its connection's `ToolSession`, and
every change of code goes through the one writer, `PackageManager`. The same operations serve an
agent through the image's MCP endpoint, which adds a change journal, a change stream with a
dependency registry, approvals and recovery. [ADR-008](../../maintain/adr/ADR-008-web-protocol-and-security.md)
governs the protocol and its security, ADR-021 C and D code modification and the tools, and
[ADR-035](../../maintain/adr/ADR-035-claude-code-mcp.md) the MCP endpoint and everything built on it.

## The server and the tool session

`manytalk serve` drives the in-image HTTP and WebSocket server of `corpus/Web-Server`. Its listener
is an actor, and every connection is a task of its own
([part 4](processes-and-scheduler.md#system-services-and-the-web-listener-as-actors)).

- **The page** — `web/`, embedded in the image as `WebAssets` by `web/embed.py` — is plain HTML,
  CSS and ES modules, one custom element per tool. It speaks JSON over one WebSocket to its
  connection's `ToolSession` (`corpus/Web-Tools`): requests answered by id, events pushed.
  `docs/use/web-tools.md` has the protocol and the shapes.
- **The session** outlives its connection: an id the tab keeps reattaches a reload to it (D42;
  WS-E9.0). It is two processes. Its front process, the connection task that started it, answers
  the browser, the diagnostics, the transcript and the server's controls. Its evaluator actor's
  turns run the evaluations and the operations that read what they answered (`inspect.*`,
  `diag.owner`, `lifecycle.regions`), so a long evaluation holds up the workspace and the inspector
  only.
- **No privilege.** Editing adds none: whoever holds the session token can evaluate code, which
  already grants everything (ADR-021 D.8; `SECURITY.md`).

**Host services beside the server** (ADR-T01 F rows H4, H5, H7, H8 and H13;
ADR-008's amendments). `corpus/Web-Server` also wraps five services for TESSERA's nodes, each an
external effect refused inside a transaction, but for the check of a signature:

- `NetSocket class >> connectToPort:timeoutMillis:` connects to a port of `127.0.0.1`, and
  `connectToAddress:port:timeoutMillis:` to another address, and both serve the connection as an
  accepted one; they answer `nil` when the connection is refused or not made in time, and signal
  `NetError` for a place the process was not granted. `beginConnectToAddress:port:timeoutMillis:`
  answers at once, over a connection that is still being made. `NetListener class >>
  onAddress:port:` listens on an address granted for it. Beyond loopback a connection carries
  nothing before it is secured.
- A connection can be secured, and one process can wait for many. `NetSocket >> secureAs:` carries it
  through TLS 1.3 before its first byte, `isSecured` tells when the handshake is over, which no
  process waits for, and `exporterFor:` answers what its two ends alone share, over which they prove
  who they are: the carrier does not. `NetSocket class >> readyAmong:timeoutMillis:` waits for the
  first of up to 1,200 sockets and listeners. `NetListener >> pendingPlaces:deadlineMillis:` bounds
  the connections that have not opened, until `NetSocket >> opened`. The web server uses none of it:
  its listener stays under `serve`'s admission.
- `SystemData`'s class side reads and writes the data directory: an append with an optional sync,
  a ranged read, a size, a listing, a delete, an atomic replace and a truncate. A path of one to
  four plain names, and every number and byte argument, is checked before the host is asked, and a
  refused or failed operation signals `SystemDataError`.
- `SystemTrust`'s class side makes, uses, lists and destroys key pairs and enrollment secrets by
  name, and answers no private key and no secret: signatures of the two schemes `#composite` and
  `#root` with a context, and codes of 48 bytes by a secret or by one derived from a master.
  `verify:of:context:key:scheme:` is pure, needs no grant and runs inside a transaction. A refused
  or failed operation signals `SystemTrustError`.
- `SystemClock class >> continuousMicros` answers microseconds since the machine's boot on a clock
  that keeps counting while it sleeps.

The grants are the command's ([part 1](layers.md#the-crates)), the operations `mt-net`'s
([part 4](processes-and-scheduler.md#system-services-and-the-web-listener-as-actors)).

Every operation runs under its process's authority, and its namespace says what kind of fact it
handles (§28.1, §31):

| Namespace | What it does |
|---|---|
| `eval.*` | evaluates |
| `code.*` | reads and changes code through logical reflection, implementors and senders too |
| `inspect.*`, `lifecycle.*` | answers what the session's own task may know |
| `diag.*` | answers implementation observations; never a lifecycle API |
| `server.*` | controls the server itself |

- `code.*` answers implementors and senders since WS-E9.1; `inspect.*` and `lifecycle.*` answer
  for the actors the task holds a handle for too (WS-E9.2).
- `diag.*` observes the scheduler's processes, the actors and their wait chains, the provisional
  attempts ([part 6](transactions.md)), the leases and scopes
  ([part 3](ownership-and-authority.md)), the collector's counters, and since M8 the workers'
  counts, each process's Workers column and restricted Level 0's mode, counts and attempts
  ([part 8](level0.md)), and since WS-Y4 the process-local young space under `--low-latency`:
  `diag.system`'s `localSpace` (`ToolSession >> localSpaceDiagnostics`, `RuntimeDiagnostics
  localSpace` grouped — what is in force, the words local and global by reason, the freezes by
  cause with the footprint bound's first as D193 (6)'s pressure, the local collections, escapes,
  the space now, the stops' take, the `Freeze` rows that froze the most, the checks; `{ on }` alone
  without the switch), shown by the System view's section of its own, and each process's local
  words and freezes in the Processes view's table, whose two local columns show only under the
  switch and which scrolls sideways where the window is narrower than its columns
  ([part 5](heap-and-collector.md#the-process-local-young-space)). Since WS-E11 (the counters'
  plan's groups A, C and D) `diag.system` answers the pressure counters too, each read generically
  and shown by a System view section of its own: `triggers` and `pauses`, the collections by what
  asked for them and by their pause with the hiccups of 50 ms and more (`ToolSession >>
  triggersOver:`, `pausesOver:` over `RuntimeDiagnostics collections`, whose new elements
  `diag.collections` names too, [part 5](heap-and-collector.md#collection-rounds)); `idleTrigger`,
  the idle trigger's counts; `transactions`, the session's transaction totals beside the live
  attempts ([part 6](transactions.md#the-provisional-attempts-view)); and `jit`, the JIT's reading,
  its exits by cause where `MANYTALK_JIT_STATS` merges them (`jitDiagnostics`,
  [part 1](layers.md#the-code-region-and-the-code-table)). Since WS-LS2 its `heap` carries the
  low-space level, episodes and least room (`heapNow:collections:compactions:` over
  `RuntimeDiagnostics lowSpace`; ADR-032 E.11), which "The heap now" shows, and the System view's
  lists wrap a long value within their section (`.mt-system-list`). Since WS-M2 its runtime options
  show the method cache's sets in force (`methodCache`, `RuntimeDiagnostics methodCache`, whose
  count of methods includes those of classes since redefined or removed; [part 1](layers.md)).
- Later subsections add `test.run`, the `changes.*` operations and `approvals.answer`.

## Browsing code

**Implementors and senders** (ADR-022 J row 7; WS-E9.1). `code.implementors` and `code.senders`
answer from a selector index that `PackageManager` keeps: two `IdentityDictionary`s from a selector
to the names of the bound classes whose own method dictionary, instance or class side, holds it.

- **Building.** The index is built at a session's first query, never at boot, since the
  code-modification epoch that tells whether it is exact starts again in every session. Since
  WS-K76 the build reads the bound classes in one pass (`Smalltalk boundClasses`), linear in
  the classes and their selectors, where a lookup per global made it quadratic.
- **Upkeep.** Every change the one writer applies maintains it in place, each advancing the epoch
  by a number the manager knows. Any other modification leaves the index at its old epoch, and the
  next query walks the classes again, so every answer is the image's at the manager's turn.
- **Protected selectors** (§1.7.4). No class defines `==`, `~~`, `~=` or `identityHash`, so their list
  of implementors is empty, and the answer's note says that the runtime answers them.
- **Senders** are found by a walk over the indexed methods' literal frames, a block's included. A
  selector the compiler inlines or sends by `sendSpecial` is named as such, since no literal
  records its sends.
- **Paging.** The browser's method menu pages both lists (100 rows a page).

**The pane menus** (WS-E10.1). Every list of the browser has a menu. Three `code.*` operations
serve them, read in the session's own process and changing nothing but through the one writer:

- `code.findClass` takes the classes bound to their names (`Smalltalk boundClasses`, one pass
  since WS-K76) and reads their names in place, matching by prefix, by capitals and by
  substring.
- `code.references` walks the methods of the bound classes for the class's global binding
  (`Smalltalk bindingAt:`, the literal a method holds for a global), bracketed by the
  code-modification epoch as the senders' walk is; the selector index has no entry for bindings.
- `code.removeProtocol` checks every method first and then removes each through
  `code.removeMethod`'s path, one `PackageManager apply:` each, so a refusal leaves the protocol
  whole.

An empty protocol exists only in the page (ADR-005: a protocol is its methods' categories, and
Tonel stores none empty).

## Editing code

### Methods

Method editing goes through the one writer (ADR-021 D.1, D.4; WS-E8.1, WS-C8.1):

- **`code.save`** is one `MethodSave` sent to `PackageManager`
  ([part 7](syntax-sources-image.md#the-one-writer)): the method is compiled in the image by
  `Compiler compile:in:classified:` on `MethodCompiler` (WS-B6.3), refused as `stale` when it
  changed after the epoch the page read it at, and installed through
  `Behavior >> addSelector:withMethod:`.
- **`code.removeMethod`** is one `MethodRemoval`.
- **`code.export`** renders a class or a package as Tonel text from reflection, the generated
  `initializeDeclaredBindings` left out and `#type` rendered from `Behavior >> instanceShape`.
- **`code.subscribe`** pushes `SystemChangeNotifier`'s change records to the tab as `code.changed`
  events, so that one tab's change refreshes another's lists.
- **The editor** is a `<textarea>` (D37, question 1). A compile error is marked at its line and
  column; a saved method's boundary-capture warnings are listed as the workspace lists an
  evaluation's.

### Classes: definition, the classifier and new versions

The manager applies the class changes over WS-A11.1's primitives (ADR-021 C.3–C.6, C.8; WS-C8.2;
[part 9](bootstrap-and-corpus.md#defining-classes-at-run-time)). A `ClassSave` carries the package
(one of the registry's, never the kernel's), the Tonel header text, the comment, the methods and
`newVersion`. Applying it:

1. `Kernel-Compiler`'s `ClassDefinitionReader` reads the header.
2. Every method is compiled first, against the definition. `ScopeAnalyser
   forDefinition:superclass:meta:` gives the compiler the context of the class that does not exist
   yet, so the in-image compiler, by B.5's `parallelCollect:` from eight methods on, answers the
   models before anything is defined. Any failure refuses the whole change before effect, every
   failure listed.
3. `Behavior primDefine:` defines the class, its argument built from the `ClassDefinition`:
   instance variables or fields, an equality key only when the header names one, the class-side
   declarations with their rules' source text, the schema and projection as pairs, the package.
4. The models are assembled and installed.
5. The class-side `initialize` runs (never `initializeDeclaredBindings`, whose facilities
   `classDefine` built into region 0: C.8).
6. `privateSealDefined`, `primBind` and `#classDefined` follow.

A class-side `initialize` that stores a fresh identity object meets ADR-011 E.3 and abandons the
definition, refused with C.8's text.

- **The classifier.** `PackageManager classify:against:`, a request that changes nothing, compares a
  header with the class's reflective state row by row (§28.6.1; ADR-021 C.4; the comparison B.4's
  headers leg makes, the type through WS-E8.4's `Behavior >> instanceShape`). It answers a
  `Classification`: `#noChange`, `#ordinary`, `#descriptorChanging` or `#refused`, the properties
  that decide it, `newVersionPossible`, and the subclasses that prevent one. Of a value class it
  compares the fields and constraints the class declares, and the whole key, the default filled in
  (`equalityKeyOfDefinition:superclass:`); a key's entry that is no field, own or inherited, and a
  constraint outside the vocabulary are refused (`valueProblemsOf:superclass:`; ADR-004's amendment of
  2026-12-25). An abstract value class with fields gets no new version (ADR-021 C.3).
- **`ClassUpdate`** applies an ordinary header change in place through `Class >> primUpdate:`
  (`#classChanged`) and refuses any other with its classification.
- **A new version.** A `ClassSave` with `newVersion` recompiles every method of the class bound to
  the name from its source against the new definition, defines the new class under that name and
  rebinds it (`#classVersioned`). The old class is retired: unbound, still linked, its descriptor,
  domain, schema, methods and instances kept, so old values keep their class and hash (§28.6.6). A
  class with subclasses gets no new version (D37 question 12).
- **`ClassRemoval`** refuses a kernel class and one with subclasses, and otherwise unbinds the name
  through `Smalltalk removeKey:`, which publishes `#classRemoved`; the class object is left to
  reachability.
- **Lint.** `manytalk lint` checks the corpus's class and package comments, and that only
  `Behavior`, `Class`, `ValueClass` and `SystemDictionary` declare the code-modification
  primitives (C.2, F.6).

### Classes and packages in the browser

The tools reach the manager's class changes through `ToolSession`, one `apply:` per operation
(ADR-021 D.1, D.2, D.6, D.9; WS-E8.2):

| Operation | Sends |
|---|---|
| `code.classify` | the classifier's request for a header the page holds |
| `code.defineClass` | a `ClassSave` (a new class or a new version), or a `ClassUpdate` |
| `code.removeClass` | a `ClassRemoval` |
| `code.definePackage`, `code.removePackage` | the package changes |

- **`code.classify`** is the dry run Save makes first. **`code.defineClass`** sends a
  `ClassUpdate` for a header of a bound name.
- **Refusals.** The session reads the header first only to know which change it is, and maps every
  refusal onto D.1's error tags, a refused header change with its classification.
- **`code.classes`** lists a retired class beside the one bound to its name, with its version and
  an identity hash by which the read operations reach it. It reads `PackageManager`'s retired index
  (`classesOfPackage:`; WS-K46), which keeps the retired versions apart by package, each a row read
  once, so that a listing reads the package's live classes alone and copies the retired rows
  (ADR-021 C.5's amendment).
- **`code.packages`** lists the registry's packages, a run-time one without a class included,
  counted from the same index (`packageCensus`).
- **`<mt-browser>`** edits a class's header and comment in its source pane and classifies before it
  saves. It offers Create new version for a descriptor-changing header and says why there is none
  otherwise (the subclasses named), lists retired classes marked and shows them read-only, and
  shows the generated `initializeDeclaredBindings` derived.
- **Sources.** Under `--sources-dir` every class and package change asks the `SourcesWriter` for
  its files ([below](#the-sources)).

## The inspector

`eval.evaluate` answers a handle for a result with state, which the session keeps in its table of
inspected objects (ADR-021 D.3; WS-E8.3): at most 64, the least recently handed out released beyond
the bound, a handle never reused.

**Who holds them.** Under `serve` a session is durable, and its evaluator actor, a `ToolEvaluator`,
holds the inspector's handles and objects (WS-E9.0). `ToolSession class >> evaluatorOperations`
forwards `eval.evaluate`, the `inspect.*` operations and `diag.owner` to it, and each is answered in
one of its turns. Only a session built without `serveAs:token:queue:control:` — one the tests or
another package build over a connection of their own — keeps them as a root of its connection's
task and reads them in its own process.

| Operation | Answers |
|---|---|
| `inspect.object` | class, kind, print string, hashes, descriptor, whether its class is retired |
| `inspect.fields` | the named instance variables, each with a handle of its own |
| `inspect.elements` | the indexed elements, paged: 64 by default, at most 256 at a time |
| `inspect.id` | the numeric object ID, on request only |
| `inspect.release` | drops a handle |
| `diag.owner` | the owning domain (`RuntimeDiagnostics ownerOf:`) |

- **IDs.** `inspect.id` answers only on request, since observing an ID reserves it (§2.5; the
  primitive `objectId`).
- **Elements.** `inspect.elements` paging was one of the administrator's cuts from 0.1 (D37
  question 6); WS-E9.2 built it, under the same authority.
- **Authority.** Every read is an ordinary read under the authority of the evaluator's turn (of the
  session's own process without `serveAs:token:queue:control:`), through the access barrier, so an
  object another principal owns, or one a live grant suspends, answers `notReadable` and nothing of
  its contents (§28.2).

A stand-in of a remote object is shown without its home: kind `protocol`, its OID and its timeline as
its fields, no elements and no object ID (`ToolSession >> isStandIn:`; ADR-T01 D.3).

## Where a debugger would be

ManyTalk has no debugger and no debug authority (ADR-021 D.5; WS-E8.4; D37, question 2); the
staged-conformance statement lists the debugger among what 0.11 leaves out (row `R-21.1-08`). In its
place:

- a failed evaluation answers its logical stack — one `{ className, selector, isBlock }` per
  activation of the session's own process, from the exception's signaller through `sender`, never
  a value — which the workspace lists under its status line. The handler that builds the answer runs
  on the evaluation's stack, under the region the evaluation selected; it builds it with
  `AllocationDomain reporting:` (WS-RG), in the evaluator's default domain where that region admits
  no allocation, whose refusal would otherwise replace the failure, and in the region otherwise;
- under `serve`, a callback's unhandled-error report reaches the `Transcript` service instead of
  standard error;
- `server.cancelConnection` cancels another tab's connection task through the cancellation
  capability the listener holds for it, reading nothing of that process;
- an evaluation may wait at its error until somebody chooses how it goes on (`waitAtError`, D243, D267): its own
  process waits in the evaluation's handler, above the signal, and makes the transfer that is chosen, a restart, a value,
  the message once more or giving up. `EvaluationQuestion` asks in the evaluator's turn, `EvaluationWait` is where the turn
  and the front process meet and where a choice, the end of the time and a cancel are put in order, and `eval.choose` brings
  the choice. The request that is answered next is put together with the choice, the front process holds a wait while it tells of
  it, and an evaluation that has given up waits nowhere again, so that every request has one reply (ADR-035's notes on a
  waiting evaluation, with a table). In the page `MtClient` keeps the request of the evaluation open over its waits, tells
  the views of them and sends the choice; the workspace shows what there is to choose, and a notice leads back to it from
  every other view;
- `server.cancelEvaluation` cancels an evaluation through the session that started it (WS-E9.0). A
  turn may go on after its cancel, in a cleanup, which nothing cuts off, or because it handled the
  failure of a scope, a collection or a transaction that took the cancellation's place (§8.7, §8.9):
  5 s after the cancel the session answers the request itself, naming the process, refuses the
  evaluator's operations with `evaluatorBusy` until the turn ends, and then evaluates again
  (`ToolSession >> giveUp:`; WS-LIM).

## Diagnostics in the tools

See: ADR-022 J row 9, N.3; D43; WS-E9.2.

- **Publication.** Each worker publishes the pid it runs in a word of its own (`Scheduler.runs`,
  two relaxed stores per run in `run_quanta`, the parked object and steps only at a world stop).
- **The Workers column.** `RuntimeDiagnostics processes` reads the snapshot inside a world stop
  under the parallel executor when another worker runs anything. Each row counts the workers
  running the process, its speculative attempts' shells and its structured operations' members at
  any depth, and a process another worker holds is named with its steps. `RuntimeDiagnostics
  workers` answers the counts (`diag.workers`).
- **Level 0.** `diag.levelZero` answers the session's Level 0 mode and counts. `diag.attempts`
  lists the speculative attempts beside the transactions, a Level 0 record holding a transaction's
  seventeen elements and then its kind, its method's class and selector and its slot.

## The sources

The browser's changes live in the running image and vanish with it — no image is saved at run time
(ADR-005) — unless `manytalk serve --sources-dir <dir>` grants the working copy the image was built
from (ADR-021 D.6; WS-E8.4, WS-E8.2; D37, question 9):

- **The writer.** The `SourcesWriter` actor then rewrites a class's Tonel file in place after every
  method save and removal, class definition, header change and new version, and a package's
  `package.st` after its definition. A class or package removal deletes nothing: a warning names
  the file to delete.
- **Confinement.** It writes through `fileWrite`, which the host confines to the Tonel files of the
  directory's packages (`mt_net::sources`; [part
  4](processes-and-scheduler.md#system-services-and-the-web-listener-as-actors)).
- **The loop closes.** `manytalk build` and `manytalk verify` from the directory then see the
  change, and the bootstrap fixpoint
  ([part 9](bootstrap-and-corpus.md)) proves that the in-image compiler,
  which compiled it, agrees with the Rust compiler on every method.

## The MCP endpoint

### The endpoint and its workspaces

`corpus/Mcp-Server`'s `McpEndpoint` answers the Model Context Protocol's JSON-RPC in both eras —
2026-07-28 statelessly, the legacy revisions through `initialize` — over whatever carries its
lines: standard input and output (WS-MC1b), HTTP (WS-MC3). It is corpus code over `Json`, the host
moving bytes only (ADR-035 C, E, J.9; WS-MC1a). It answers one message after the other, so it looks at
the length of a message's numbers and names before it uses them (`McpEndpoint class >> messageIn:` and
`idIn:`, `McpTools class >> problemOf:for:`; ADR-035 E.6).

Each tool is one `ToolSession` operation or a few, so the browser and an agent share one
implementation:

- the browsing and the code tools are answered by the endpoint's own session, which evaluates
  nothing;
- `evaluate`, `answer_evaluation`, `inspect` and `release` are answered by the durable session of the workspace their
  handle names: a tab's two processes over an in-image channel instead of a WebSocket, its front
  process named `session <n> mcp <name>`, bounded and closed when idle. A call may be several
  requests (`inspect` sends four), one call at a time; its cancel names the first and the last of them, and the
  session ends them all, the running one last (`ToolSession >> cancelRequestsFrom:through:in:`).

`answer_evaluation` is `eval.choose` for an evaluation that `evaluate` with `waitAtError` left waiting at its error
(D243, D267; [above](#where-a-debugger-would-be)). The first call has been answered, no call is open, and the
workspace is busy. The session says with every error meanwhile what waits, and the endpoint words the choices from
that. A cancel names the requests of its call, so that one of a later call leaves the waiting evaluation alone; and a
call that is cancelled just as its evaluation begins to wait is answered with the evaluation's end
(`McpEndpoint >> takeReply:from:`; ADR-035's table of what a cancel ends).

### Tests in the running image

`ToolSession`'s `test.run`, the MCP tool `run_tests`, runs SUnit tests in a turn of the session's
evaluator, so that the session's own cancel ends it as it ends an evaluation (ADR-035 E.3, E.4;
WS-MC2).

- **Isolation.** `TestRunner isolated` runs each test as the fork of a `TaskScope` that a `Task`
  owns. The runner waits through a second `Task`, which a watchdog `Task` cancels when the test's
  limit has passed; it then cancels the test. The fork's handler records a failure's safe
  description and stack in a shared cell as data (`AllocationDomain reporting:`, as above). What a
  failure in a child of the test says of the test is decided before that, in `TestCase >> runCase`
  ([part 9](bootstrap-and-corpus.md#what-a-failed-test-says)).
- **A test that does not end.** A cleanup of `ensure:` that has begun cannot be cancelled (§8.3), so
  a cancelled test has a grace of 2 s; the runner then leaves it, records an error naming its
  process, lists it in `stillRunning` and goes on (WS-LIM).
- **Hygiene.** Between tests the runner keeps `manytalk test`'s hygiene in the image. The
  scheduler's script and the fault governor are the runtime's, so a script the test installed —
  known by the install's number and the installer token the test's processes inherit — is
  uninstalled (`scheduleInstalled`, `scheduleUninstall`), the governor cleared (`faultClear`) and
  the change journal's recorder the test found put back. Its cleanup cancels the test's task and
  waits for it and the watchdog on every exit, a cancel's included, so that no process of the run
  outlives it but a test left as above.
- **Progress.** A workspace's evaluator writes the run's progress into the control cell it shares
  with the endpoint: the count of tests done last, after the name of the test that runs next; the
  endpoint reads the count first (WS-K31). Each test's end extends the call's deadline, up to a cap
  for the whole run, and a run its cap or a cancel ends answers with the counts so far.
- **Schedules.** In a served image `runSchedule:during:` skips: a schedule script is runtime-wide
  (ADR-011 A.1) and would steer the listener and every session.

### Waiting without polling

The endpoint's loop (`serveFrom:`, `McpHttp >> serveRound`) and each workspace's durable session
(`ToolSession` over an `McpChannel`) wait for an event or their next deadline instead of sleeping
20 ms between rounds (D189's M0; slice WS-K89; ADR-035's notes of the slice):

- **The protocol.** A round reads the process's event count, looks at every input, and with
  nothing to do waits with the count it read (`Processor awaitEventAfter:forMillis:`).
- **The signals.** Each input is a queue or a cell the waiter watches (`SharedQueue >> watchPuts`,
  registered before its producer holds it), a future it watches (`Future >> watchSettlement`, a
  workspace's front process and a session's evaluator answers), or the host's line channel, whose
  feeder signals the serving process.
- **The deadlines** are the endpoint's `nextDeadline` — idle closes, call limits, progress,
  approvals, tasks, closing graces, the floor while read-only — and a session's two graces, the one
  for a page that comes back and the one for a cancelled turn.
- **The backstop.** No wait lasts over a second; a backstop wake looks at every input without
  allocating, and work it finds that no signal announced is a missed wake, counted and named on the
  Transcript. A quiet image with a workspace open wakes about twice a second (the endpoint's and
  the session's backstops) and allocates nothing; until 0.8.1 it woke 37 to 90 times a second and
  allocated 240 to 306 million words an hour (ADR-035's notes of the slice).

A browser tab's session and an HTTP exchange's connection task still poll their sockets, and an
idle parallel executor still looks for work every 2 ms.

### The stdio host

`manytalk mcp` is a front and a body (ADR-035 C.3, J.9; D127; WS-MC1b):

- **The front** holds the project's lock (a marker since WS-MV5: a second process serves
  read-only), the leftover temporaries, `SIGINT`, `SIGTERM` and `SIGHUP` (WS-K38) caught by
  `mt-platform`'s `on_termination`, and the line channel.
- **The body** builds and loads the image and serves until the channel's input ends, knowing
  nothing of the process that started it, so that a supervisor can run it as a child
  ([below](#supervision)).
- **Lines.** The channel's reader and writer threads move lines and nothing else. The image takes
  and puts them through two host primitives, `stdioReadLine` and `stdioWriteLine`, which the host
  grants to the process that serves the endpoint alone (`Host::admits`).
- **Setup.** That process first runs the setup — the sources writer and, with `--web-port`, the
  listener — and is then re-armed with the carrier's `serve`, so that the process-owned endpoint
  and its workspaces are its own.
- **The browser.** With `--open` (or `--browser on`; WS-CC3) the body launches the default browser
  on the listener's URL between the two, through `serve`'s launcher, for the first image of the
  first child alone (`mcp::OpenBrowser`); a URL of any other shape than the page's is refused first.
- **Standard error** passes a bounded writer thread, so that a client that does not read it never
  holds the interpreter up.

### Supervision

`manytalk mcp` and `manytalk serve --project --mcp` are a parent and a child of one binary
(`crate::supervisor`; the child marked by `MANYTALK_SUPERVISED`; ADR-035 J.6; D122, J4 (a), J5 (b);
WS-RJ2). The parent keeps the client's channel, the lock, the signals and, under `serve`, the port
and both tokens. The child runs the body over a framed pipe pair:

| Prefix | Lines |
|---|---|
| `m ` | messages |
| `c ` | control lines: the start, `ready`, `stopped`, `stop` |
| `h ` | health lines, from `HostProgress` and the shared heap's open safepoint round |

- **The watchdog.** The child's reporter thread writes the health lines. The parent's watchdog
  takes a child for hung on silence, on a host loop whose slices stopped ending, or on a request
  past its own deadline (a `Tracker` of the requests in flight, per workspace). An evaluation that waits at its
  error is no request in flight.
- **Restarts.** A crash or a hang is a kill and a new child, whose journal recovers the session
  ([below](#recovery)); the parent answers the requests in flight. Three restarts within ten
  minutes are the limit.
- **Under `serve`** the parent forwards each connection on the held port to the child's private
  listener, which the host binds and `mt-net` adopts (`ServicePool::adopt_listener`) with a
  `Handshake`: the parent's secret read first, then the child's greeting sent, which the parent
  checks before it forwards a byte. A passed deadline makes the parent ping the endpoint, and only
  one that does not answer is hung. The image serves the adopted handle
  (`McpHttp serveOn:listenerHandle:…`).
- **Ending.** A child whose parent vanished ends at once. After the end of the client's input the
  child answers what was queued and then begins its stop. One left idle without beginning it —
  every line answered, no host work or collection — is killed as a hung one after the watchdog's
  `stop` (5 s), so that no idle image outlives its client holding the project's lock; a signal
  meanwhile stops one that makes no progress for 5 s (WS-K63).

### Streamable HTTP

`manytalk serve --mcp` routes `POST /mcp` beside the page and `/ws` on the one listener actor
(ADR-035 C.5, D.3; WS-MC3).

This endpoint runs in the image that `serve` runs, on the parallel executor with compiled code; the one of
`mcp` runs on the reference executor (D170, D269;
[part 2](processes-and-scheduler.md#executors-and-workers)).

- **Exchanges.** Each request stays a connection task (`McpHttpExchange`). It checks the protocol
  headers against the body, puts the message on the endpoint's inbox — a queue of many producers
  (the tasks, and the listener's `stop`) and one consumer — with the reference of a reply queue of
  its own, and waits on that queue while it polls its socket. A client's closing of a modern
  response stream thus reaches the endpoint as that request's cancellation.
- **The carrier.** The endpoint's carrier (`McpHttp`) runs in the process `serve` re-armed after
  its setup doit, as `manytalk mcp`'s does. The endpoint stays transport-free, told only which
  message ends an exchange and which call its client gave up.
- **Tokens and origins.** Both tokens are made by the command, apart from the image's body, and
  handed in (J.9). The handler checks `Host` on every route and `Origin` on `/ws` and `/mcp`
  before any token.
- **The front's duties** (WS-MC3b). The front also holds C.3's project lock under
  `--project --mcp`, and a watcher thread that, once `SIGINT` or `SIGTERM` (`SIGHUP` too, WS-K38)
  has set the flag of D127's handler, removes the token files and ends the process as the signal
  would have (D134).
- **Leftover tokens** (WS-K53). Each token file's holder is recorded in the default token
  directory: a file the server holds the system's lock on, which goes with the process however it
  ends, and a record naming the token file. Every start, and `manytalk mcp header`, removes the
  files a kill or a crash left (`token_holders`).
- **Reading.** `NetSocket` reads in time proportional to a read's length: its buffer slides or
  doubles, and a long count is read in chunks kept as they arrive, so that its memory follows what
  arrived. Only `/mcp` reads a body.

## The change journal and recovery

### The change journal's seam

Every change made through the tools and the package manager, every evaluation and every change
record passes one seam, `ChangeJournal record:` (ADR-035 J.9; WS-MC1a):

- `PackageManager`'s turn records each change in apply order, under a sequence number of its own;
- the session records the files its writer wrote for it under that number (the writer's turns ask
  the manager, so the manager's turn cannot wait on it), and every evaluation with its source and
  outcome, after each choice that somebody made while it waited at an error (`#choice`, D243);
- the endpoint records each change record the tools did not make, and a gap entry for any its feed
  missed;
- every reply waits for its entries.

**Primitives announce themselves** (ADR-035 K.2; WS-MV1). What an evaluation changes through a
code-modification primitive's own selector (`primAt:put:`, `primRemoveKey:`,
`primAddSelector:withMethod:`, `primRemoveSelector:`, `primDefine:`, `primBind`, `primUpdate:`,
`ValueClass primNamed:…`) announces itself and is an `#installed` entry.

- The private primitive methods those selectors wrap change code unannounced only in the build's
  load step or for the code-modifying classes' methods, and announce when anything else sends
  them.
- A primitive method a program compiles under its own name is the notifier's backstop's, reported
  as a gap, and recovery still lists an evaluation whose epochs no entry covers.

### Recovery

Snapshots and the change journal recover a session (ADR-035 J; D122; WS-RJ1):

- **The recorder.** Under a project the endpoint installs a recorder actor, `McpJournal`, which
  appends each entry of the seam as one line of `build/journal/journal.jsonl` through the host's
  confined `fileAppend`, before the call that made it is answered.
- **Units.** A unit closes at a quiet point after an end intent (`checkpoint`; the plugin's hooks
  as hints). The sources writer takes its snapshot in its own turn — every Tonel file hashed into
  a content store and a manifest per unit — and the journal records the close.
- **Recovery at a start.** The host's half (`crates/manytalk/src/journal.rs`) reads the journal as
  untrusted data at a start that finds a session without its clean stop. It restores the image's
  own writes since the last unit from the store and builds the image. The image installs again the
  methods evaluations installed and offers what followed (`replay_entry`, `replay_unit`, each
  checked against its target's prior state).
- **Rewind.** The host follows every write into the sources root, so that a comparison before each
  call finds files that no longer match — Claude Code's rewind. `rewind_image` rebuilds the image
  from a unit's files in the same process, the channel kept.

## The change stream and the dependency registry

### The stream and the registry

See: ADR-035 K.2, K.3; D140; WS-MV1.

- **The stream.** `SystemChangeNotifier` numbers what it publishes (`seq`, in acceptance order),
  names each record's package and writer, keeps the latest 1 024 for replay, and counts the
  epoch's advances its records cover, so that a change no record announced shows as a gap. A
  browser tab subscribes with `changes.subscribe { since? }` and receives `changes.changed` and
  `changes.gap`.
- **Aspects.** The notifier's service also holds the dependency registry. `CodeAspect` values name
  code by place: a method; a class's definition, comment or protocols; a package's classes or
  record; the packages; the implementors, senders and references lists; a whole class or package.
- **Dependents.** `anAspect addDependent: aCodeDependent` registers a workspace or a tab (its owner
  word, the actor or queue told). Every record is matched against the table and delivered as
  `update:with:from:`: once per dependent, never to the change's own maker, at once for a change
  between a read and its registration.
- **Bounds.** 2 000 registrations a workspace and 500 a tab, coarsened to the class and then
  dropping the oldest implicit ones.

The browser's views (WS-MV2) and the MCP workspaces' reads, `watch` and the notices in replies
(WS-MV3) build on it.

### The browser on the stream

The page's browser is a view of the code (ADR-035 K.3; WS-MV2):

- **Watching.** `ToolSession`'s `changes.watch` registers what it shows as `CodeAspect`s for a
  `CodeDependent` of its own (the tab's session and the view, a `ToolView` with its queue), and its
  notices drive the browser's reloads. A gap reloads what it shows and checks the open editor
  against the image.
- **Bases and conflicts.** The editors keep a base: an epoch, a class's header and comment, or
  *absent* for a New pane. `PackageManager`'s turn compares it as it compares a journal replay's
  prior state, in the one form an MCP write's base takes too (an expectation list). A conflict is
  shown side by side (`web/mt-browser.js`), never overwritten.
- **The page's own views.** The page keeps the stream itself (`web/mt-changes.js`: the Changes
  view, Follow) and reads the marks of what the MCP workspaces depend on (`changes.marks`, the
  registry's owners by prefix). The listener actor (`HttpServer`) carries the sessions' activity to
  the Processes views.

### Notices, the gate and the user's approval

See: ADR-035 K.4; D140; WS-MV3.

- **Notices.** Each MCP workspace is a `CodeDependent` whose queue the endpoint drains into its
  pending notices. A read naming the workspace registers what it read from the stream's `seq`
  before it, a write its target.
- **Delivery.** A reply to a call naming the workspace heads its notices, which delivers them, in
  batches within what Claude Code keeps whole (an error reply's 9 500 characters, a success's
  45 000).
- **The gate.** Before a call that changes or runs code the endpoint flushes the notifier and
  refuses the call with `dependenciesChanged` while any notice is undelivered.
- **Watching.** The watch task, an `McpTask` too, completes when the workspace has a notice, its
  result delivering nothing; `notices` counts a client's workspaces' notices for the plugin's
  prompt hook.
- **Low space** (ADR-032 E.11.10; D200; WS-LS4). The endpoint registers its process with the heap's
  low-space level changes (`RuntimeDiagnostics watchLowSpace`, in `serveInbox:`); each round
  compares their count (`lowSpaceChanges`, allocation-free, which `probe:` reads too) with the one
  it handled last and tells every open workspace the present state: its undelivered `lowSpace`
  notice gives way to one of the present state, none where the state is the one it was last
  delivered (`McpWorkspace >> lowSpaceTold`, set by `deliver:`); it is kept beyond the
  workspace's notice limit, one at most. Such a notice never holds a call (`hasGatingNotices`), completes a watch task and is counted; a workspace opened in low space is
  told with its first reply; `image_info` carries `lowSpace`. A browser tab's pump pushes
  `system.lowSpace` at each change and `session.attached` carries a state that is not normal
  (`ToolSession >> pushLowSpaceIfChanged`, `lowSpaceAtAttach`); the page shows a banner
  (`#low-space-notice`). Both read the heap through a seam the tests stub (`stubLowSpace:`).

**Other writers' code.** A workspace's evaluation cannot install or remove another writer's method:
the install point refuses it (`CodeChangeConflict`, from the notifier's record of each method's
last writer). Nor can it rebind the change journal's writer or origin to pose as another
(`ChangeJournalBinding`). The class-level and global changes of a workspace's evaluation are
checked as its method installs are (the notifier keeps each name's last writer).

**Bases.** Every write carries a base: the target's kind, the epoch it was read at and the image's
hash of its text. It is checked against the target now and against the endpoint's record of each
target's latest writer, which the endpoint's change feed keeps and the change journal restores at
a start. The package manager's turn checks it again against the state the write read before its
check (`PackageManager class >> expectationOf:`, the expectation list the class pane's base uses
too).

**Approval.** A write whose target's latest writer is another asks the user by MCP elicitation,
in the form the client's era supports:

- 2026-07-28's `input_required` with a `requestState` naming a record of the endpoint's
  (`McpApproval`, single-use, ten minutes);
- the legacy era's `elicitation/create` request on the call's stream;
- an approval task (`McpTask`, the tasks extension's `tasks/get`, `tasks/update`,
  `tasks/cancel`).

Every answer is settled by one path, and the same dialog guards a unit closed over files that
differ, bound to their digest. The dialog holds only where no Claude Code hook answers it. Every
approval is also published to the listener serving the tabs (`ApprovalBoard`), answered from a
live tab's session (`approvals.answer`) and settled by the same path; a 2026-07-28 retry and the
model's repeated call find the page's answer, and `--approve-in browser` makes it the only yes
(WS-MV3b; D142).

**Containment** (WS-MV6; ADR-035's WS-MV6 notes):

- An actor a workspace's evaluation spawns carries its writer into every turn
  (`ChangeJournalCarrier`), through `Actor privateSpawn:spec:` too, the spawn primitive spawning
  for `Actor`'s own methods alone.
- The services a program can reach take their protocol alone (`ActorMessage >> runOn:` asks
  `acceptsActorMessage:`, the primitive `actorMessageSelector`) and plain data alone, told by class
  (`SystemChange class >> isPlainData:`).
- What crosses back into the endpoint, a tab or the Transcript is a String.

### Files on disk and a second process

See: ADR-035 K.7, K.8; D140, K6 (b), K7 (a); WS-MV5.

- **Bases on disk.** The host keeps the base of every Tonel file of a granted sources root — what
  the image last read, wrote or took in (`crates/manytalk/src/sources.rs`) — and compares the file
  with it before every `fileWrite`, refusing a write over a file changed since.
- **Polling.** The sources writer polls the files against the bases (`sourcesDiverged`; before each
  MCP call, every two seconds while a tab is connected). It cuts a differing file and its base into
  chunks, compares them with the image and publishes each change on disk as a record of the writer
  `disk`, which the registry delivers to the views and workspaces that registered the target.
- **Taking changes in.** A session refuses a change of such a target before effect.
  `code.loadFromDisk` (the page's Load from disk…, the endpoint's `adopt_changes` after the user's
  approval) takes the disk's versions in through the manager, a `package.st`'s too, read by
  `ClassDefinitionReader readPackage:` and taken in as the package's redefinition (WS-K45).
- **The project's lock** (C.3) is a marker: the process that takes it writes; another serves the
  project read-only (`Floor`: no journal, an image of its own, every write refused).

**Taking over** (K.7; WS-MV10; `crates/manytalk/src/takeover.rs`). The read-only process takes
writing over when the writer ends:

1. the process that holds its floor — the supervisor's parent, or a browser-only server itself —
   tries the marker every two seconds;
2. once it holds it, it describes itself, removes a writer's leftovers and tells its body (the
   control line `{"floor": …}` under a supervisor);
3. the body opens the change journal — a session the writer left without its stop ended, not
   recovered under the running image — before it opens the host's floor;
4. the image's sources writer reads the floor at every poll, the endpoint starts the journal and
   says so in its next reply, and each tab's session pushes `session.floor`.

A file the writer changed stays refused by the compare until it is taken in.

## The Claude Code plugin

The plugin is nothing of the runtime (ADR-035 H; WS-CC1). `claude-code/` is a marketplace of one
plugin, `manytalk`, whose server `image` is `manytalk mcp --project` for the session's project,
with six skills and the evals, shipped in the release archive.

- **Held to the release** by `tools/plugin_check.py` in `scripts/check.sh`: the manifests at the
  workspace's version; the tools the skills and the guide name in the image's table
  (`manytalk mcp --list-tools`); the tables rendered from it (the workflow skill's
  `references/tools.md` and, since WS-CC2, the guide's); the skills' examples evaluated, those made of tool calls against a server; the
  server's instructions within their bound ([Claude Code](../../use/claude-code.md), the guide to
  developing applications with Claude Code).
- **Options** — the binary, the watch task and `browser` (WS-CC3) — reach the binary as flags its
  `.mcp.json` always passes, a placeholder left unexpanded read as off.
- **Checkouts.** A checkout's binary finds the checkout's corpus for a project
  (`session::find_corpus`), so the plugin's entry serves a checkout's binary too.
