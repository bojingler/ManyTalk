# 10. The web tools and the code-modification path

**Modules:** `web` · `claude-code` · `corpus/Web-Tools` · `corpus/Web-Tools/ToolSession.class.st` ·
`corpus/Web-Server/ApprovalBoard.class.st` · `corpus/Mcp-Server` · `corpus/System/ChangeJournal*.st` ·
`corpus/System/CodeRegistry*.st` · `corpus/System/CodeDependent.class.st` · `crates/manytalk/src/serve.rs` ·
`crates/manytalk/src/mcp.rs` · `crates/manytalk/src/channel.rs` · `crates/manytalk/src/journal.rs` ·
`crates/manytalk/src/journal` · `crates/manytalk/src/supervisor.rs` · `crates/manytalk/src/project.rs` ·
`tools/plugin_check.py` · `claude-code/plugins/*/skills/*/SKILL.md` · `claude-code/plugins/*/commands/*.md` ·
`corpus/System/PackageManager.class.st` · `corpus/System/RuntimeDiagnostics.class.st`

The image serves its own development tools (decision D4): `manytalk serve` drives an in-image HTTP
and WebSocket server, a page in the browser speaks JSON to its connection's `ToolSession`, and
every change of code goes through the one writer, `PackageManager`. The same operations serve an
agent through the image's MCP endpoint, which adds a change journal, a change stream with a
dependency registry, approvals and recovery. [ADR-008](../../maintain/adr/ADR-008-web-protocol-and-security.md)
governs the protocol and its security, ADR-021 C and D code modification and the tools, and
[ADR-035](../../maintain/adr/ADR-035-claude-code-mcp.md) the MCP endpoint and everything built on it.

Two parts belong to this one. [Part 11](web-server-and-sessions.md) has the server: the routes and the tokens, the processes
of a session, the MCP endpoint over HTTP, and how the image and the files on disk are kept in step.
[Part 12](web-protocol.md) has the messages, operation by operation.

## The server and the tool session

- **The page** — `web/`, embedded in the image as `WebAssets` by `web/embed.py` — is plain HTML, CSS and ES modules, one
  custom element per tool ([which element sends what](web-protocol.md#where-it-is-implemented)). It speaks JSON over one
  WebSocket to its session, a `ToolSession` (`corpus/Web-Tools`): requests answered by id, events pushed.
- **The session** outlives its connection and is [two processes](web-server-and-sessions.md#a-session), so that a long
  evaluation holds up its own tab's workspace and inspector only.
- **No privilege.** Editing adds none: whoever holds the page's token can evaluate code, which grants everything already
  ([Security](../../../SECURITY.md)).
- **Every operation runs under its process's authority**, and its name says what kind of fact it handles (§28.1, §31):
  `code.*` is logical reflection, `inspect.*` and `lifecycle.*` say what the session may know of what it holds, and `diag.*`
  observes the implementation and is never a lifecycle API.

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
- **Extension categories.** Beside the two it keeps each class's categories with a star. From them
  a new package is judged, and the export of a package finds the classes that the package adds
  methods to (`classesExtendedBy:`).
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
  `Classification`: `#noChange`, `#ordinary`, `#layoutChanging`, `#descriptorChanging` or `#refused`, the
  properties that decide it, `newVersionPossible`, and the subclasses that prevent one. Of a value class it
  compares the fields and constraints the class declares, and the whole key, the default filled in
  (`equalityKeyOfDefinition:superclass:`); a key's entry that is no field, own or inherited, and a
  constraint outside the vocabulary are refused (`valueProblemsOf:superclass:`; ADR-004's amendment of
  2026-12-25). An abstract value class with fields gets no new version (ADR-021 C.3).
- **`ClassUpdate`** applies an ordinary header change in place through `Class >> primUpdate:`
  (`#classChanged`) and refuses any other with its classification, but for other instance variables.
- **Other instance variables** (§28.3; D274; ADR-021's amendments "New variables by the tools" and
  "Variables go, move and get other names", "The tools say what happens") are `#layoutChanging` where nothing else beside them is more than
  ordinary. `ClassUpdate renamed` says which only get another name; where one goes and another comes it has to, and the header is
  `#refused` until then. The methods that use a variable which goes come along, those of classes below too, or the change is refused
  with their names. Those whose variable only gets another name get it into their sources by themselves
  (`VariableRenamer`; `renamedMethods:by:in:to:`). What becomes of each variable is a `VariableChanges`, which the classification and
  the result carry; the sentences about it are written there alone, for the browser and for MCP.
  `PackageManager >> reshape:by:to:from:` compiles what the change brings, and one event
  ([part 8](bootstrap-and-corpus.md#a-changed-class-layout)) makes all of it: the class and the
  objects that exist, the ordinary changes of the header, the `ClassUpdate`'s methods, and the methods
  that meant a class variable or a global by the new name. A new class variable whose name such a
  method uses goes the same way, with no layout in the event. The layout epoch is read before the
  class's variables are, so a layout that changed meanwhile makes the turn begin again.
  `layoutChangeOf:to:renamed:` says what stands in the way otherwise, as a sentence with what to write
  instead (`Classification >> reason`); the dry run asks the primitive besides (`#check`), which also
  counts the objects, and those that have a value in a variable that goes. One `#classChanged` record names the `properties`, and in
  `newMethods` the methods that came along, those of classes below too, and those that only got a variable's new name (`#rewritten`).
  `CodeRegistry >> deliver:light:` tells whoever listens to one of them by itself of that method (`SystemChange >> asChangeOf:`), beside
  the class for whoever listens to both.
- **The objects of a remote class** keep their variables, and the browser offers no new version of it.
  The sentence comes from the class side of the nearest class up the line, whose `layoutAdvice`
  declares it in a pragma. The manager reads it and runs nothing: a program's class side never
  runs in its turn.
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
  `ClassUpdate` for a header of a bound name, and has the files of the classes below rewritten whose methods
  came along or got a new name (`writeSourcesBelow:methods:into:`).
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
  saves. Where a change of the instance variables leaves something open, it asks first, in the question box under the header
  (`#askNames`, `#askRemoval`): whether a new variable is an old one under another name, whether values may go, and for the methods that have to
  come along corrected, with their sources to edit. The save says what was answered (`removed`, each method's `base`), and where the image
  refuses it because more would go by then, `#saveTold` asks again with what is so now. What was written into the methods stays in
  `#corrections` until the class is saved. Afterwards it shows the image's `report`. It offers Create new version
  for a descriptor-changing header and says why there is none otherwise (the subclasses named), lists
  retired classes marked and shows them read-only, and shows the generated
  `initializeDeclaredBindings` derived. `<mt-inspector>` asks for the object it shows again when the
  stream tells of other instance variables.
- **Sources.** Under `--sources-dir` every class and package change asks the `SourcesWriter` for
  its files ([below](#the-sources)).

## The inspector

`eval.evaluate` answers a handle for a result with state, and the session keeps the object under it. The
[operations](web-protocol.md#objects) read one object at a time: its class, its hashes, its fields, a page of its elements.

**Who holds them.** The session's evaluator actor does, and answers each request in a turn of its own. Only a session that is
built over a connection of its own, as the tests do, keeps them as a root of its connection's task and reads them in its own
process.

**Authority.** Every read is an ordinary read under the authority of the evaluator's turn, through the access barrier. So an
object that another principal owns, or that a live grant suspends, answers `notReadable` and nothing of its contents (§28.2). A
process holds no reference to another one's owned storage but under such a loan, for an owned object never crosses a boundary
(§7); what is left is an alias that somebody kept of an object which has moved on. Tentative writes of a transaction are invisible
to these reads, which run outside any.

**IDs.** `inspect.id` answers only on request, since observing an ID reserves it (§2.5; the primitive `objectId`).

A stand-in of a remote object is shown without its home: kind `protocol`, its OID and its timeline as
its fields, no elements and no object ID (`ToolSession >> isStandIn:`; ADR-T01 D.3).

## Where a debugger would be

ManyTalk has no debugger and no debug authority (ADR-021 D.5; WS-E8.4; D37, question 2); the
staged-conformance statement lists the debugger among what 0.11 leaves out (row `R-21.1-08`). In its
place:

- a failed evaluation answers its logical stack — one `{ className, selector, isBlock, source?, sourceLeftOut? }` per
  activation of the session's own process, from the exception's signaller through `sender`, never
  a value — which the workspace lists under its status line, each with the line of its source in which it is and the expression
  there underlined (`ToolSession >> tellPlaceOf:by:in:`, by `SourcePositions`, which compiles each method once and 10,000 characters at most), and Claude's answer for the ten innermost
  (`McpEndpoint >> writePlaceOf:on:`); of an exception whose signaller's
  activation has ended there is none (§28.1). The handler that builds the answer runs
  on the evaluation's stack, under the region the evaluation selected; it builds it with
  `AllocationDomain reporting:` (WS-RG), in the evaluator's default domain where that region admits
  no allocation, whose refusal would otherwise replace the failure, and in the region otherwise;
- under `serve`, a callback's unhandled-error report reaches the `Transcript` service instead of
  standard error;
- `server.cancelConnection` and `server.cancelEvaluation` [end a session or an evaluation](web-server-and-sessions.md#cancelling)
  through the capability of whoever started it, and read nothing of the process that ends;
- an evaluation may wait at its error until somebody chooses how it goes on (`waitAtError`, D243, D267): its own
  process waits in the evaluation's handler, above the signal, and makes the transfer that is chosen, a restart, a value,
  the message once more or giving up. `EvaluationQuestion` asks in the evaluator's turn, `EvaluationWait` is where the turn
  and the front process meet and where a choice, the end of the time and a cancel are put in order, and `eval.choose` brings
  the choice. The request that is answered next is put together with the choice, the front process holds a wait while it tells of
  it, and an evaluation that has given up waits nowhere again, so that every request has one reply (ADR-035's notes on a
  waiting evaluation, with a table). In the page `MtClient` keeps the request of the evaluation open over its waits, tells
  the views of them and sends the choice; the workspace shows what there is to choose, and a notice leads back to it from
  every other view.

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

**Where the numbers come from.** The session reads a record of `RuntimeDiagnostics` and gives its elements names
(`ToolSession class >> …FieldNames`), so that one which a later runtime appends still reaches the page:

| Operation | Readers |
|---|---|
| `diag.processes`, `diag.workers` | `processes`, `ledgerCounts`; `workers` |
| `diag.attempts`, `diag.levelZero` | `attempts` ([part 6](transactions.md#the-provisional-attempts-view)); `levelZero` ([part 8](level0.md)) |
| `diag.actors`, `diag.waitChains` | `actors`, `actorCounts`; `waitChains` |
| `diag.grants`, `lifecycle.regions` | `leases`, `scopes`, `ledgerCounts` ([part 3](ownership-and-authority.md)); the region's own protocol, as its owner or through its `control` |
| `diag.collections` | `collections` ([part 5](heap-and-collector.md#collection-rounds)), by what asked for them; `byLayoutChange` are those of a changed class layout |
| `diag.owner` | `ownerOf:` |
| `diag.system` | all of `workers`, `seed`, `levelZeroMode`, `speculationWindow`, `ledgerCounts`, `actorCounts`, `heap`, `lowSpace`, `collections`, `compactions`, `copyThreads`, `weakReferences`, `levelZero`, `localSpace` ([part 5](heap-and-collector.md#the-process-local-young-space)), `idleTrigger`, `transactions`, `jit` ([part 1](layers.md#the-code-region-and-the-code-table)), `methodCache`, and `Actor defaultMailboxCapacity` |
| `system.collectGarbage`, `system.set` | `collectGarbage`, `collectGarbageCompacting`; `copyThreads:`, `compactionSetting:` |

`copyThreads` has no operation of its own but for `diag.system`. An exit of compiled code is counted on its worker alone; the
page adds no count to that path, which is why the JIT's exits show only while `MANYTALK_JIT_STATS` merges them.

## The sources

The browser's changes live in the running image and vanish with it — no image is saved at run time
(ADR-005) — unless `--sources-dir` or `--project` grants a directory of Tonel files. The `SourcesWriter` actor then writes
each change into them, [in place](web-server-and-sessions.md#writing-the-sources), and
[follows what changes there from outside](web-server-and-sessions.md#files-that-change-outside-the-image). A method is in one file
of its class: before one goes into another file, the writer looks where it is, also in folders that it can't write. And no class's file is written over by another class, whose
name differs in capitals alone.

**The loop closes.** `manytalk build` and `manytalk verify` from the directory then see the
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

**No reply is longer than a model reads** (ADR-035 E.6). Lists come in pages that end where the text would pass 45 000
characters (`fitting:rows:`), the files that changed on disk are named up to fifty and counted by package beyond (`putDivergedInto:`), and an
export of more than 190 000 characters is refused as soon as it passes them.

`answer_evaluation` is `eval.choose` for an evaluation that `evaluate` with `waitAtError` left waiting at its error
(D243, D267; [above](#where-a-debugger-would-be)). The first call has been answered, no call is open, and the
workspace is busy. The session says with every error meanwhile what waits, and the endpoint words the choices from
that. A cancel names the requests of its call, so that one of a later call leaves the waiting evaluation alone; and a
call that is cancelled just as its evaluation begins to wait is answered with the evaluation's end
(`McpEndpoint >> takeReply:from:`; ADR-035's table of what a cancel ends).

**Workspaces and limits.** Eight workspaces are open at most; one more closes the idle one that was used longest ago, and is
refused while all are busy. One idle for an hour is closed. A call has the client's limit or the tool's: an evaluation
60 s, each test 10 s, at most 1 500 s over standard input and output and 240 s over HTTP
([the tools](../../use/claude-code/tools.md#limits)). A limit is a cancel like any other, and a cleanup that has begun outlives it
(§8.3). Then `evaluate` and `inspect` are answered 5 s after it, with the tag `timeout` and the process in
`stillRunning`, and the evaluator stays taken until that process ends: the workspace refuses with `evaluatorBusy` what needs
it, and answers the rest. `cancel_evaluation` of such a process asks once more and answers `cancelled: false`.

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
- **Hygiene.** Between tests the runner keeps `manytalk test`'s hygiene in the image: Level 0's predictor starts afresh
  before each test, and the `Transcript` service is drained after it. The scheduler's script and the fault governor are the
  runtime's, so a script the test installed — known by the install's number and the installer token the test's processes
  inherit — is uninstalled (`scheduleInstalled`, `scheduleUninstall`), the governor cleared (`faultClear`) and the change
  journal's recorder the test found put back. Its cleanup cancels the test's task and waits for it and the watchdog on every
  exit, a cancel's included, so that no process of the run outlives it but a test left as above.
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

A browser tab's session and an HTTP exchange's connection task still poll their sockets.

### Work beside the loop

What the endpoint's own session does for a call, and what the endpoint asks the package manager or the sources writer, may take
minutes. So it runs in a `Task` (`McpWork`) or is a request already, and the handler waits for it in
`McpEndpoint >> await:ending:steps:mayEnd:` (ADR-035's note "a tool call that takes long"). From a quarter of a second on
that wait is a small loop of its own, `serveBeside`. It answers pings, hears cancels and serves the workspaces' calls that ask for no code; while
the call writes code, only the evaluations that run already. Every other message is put aside and taken, in its order, before the carrier's
next. Nothing served there may ask for code or wait, since the handler is still on the stack. Every five seconds the loop looks whether
the work moves. If nothing but the endpoint has run for a minute, or the work takes longer than half an hour, pings are kept, and
the supervisor restarts the image.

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
  past its own deadline (a `Tracker` of the requests in flight, per workspace) whose endpoint then answers no ping. An evaluation that waits at its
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
- **Ending.** A child whose parent vanished ends at once, whatever it does: the end of its pipe means nothing else, since the
  parent closes it only after a signal's stop. After the end of the client's input the
  child answers what was queued and then begins its stop. The host can't see from its queue when that is: beside a call that takes
  long the endpoint takes what waits, and puts it aside. So the endpoint says how many lines it has taken and not done
  (`McpEndpoint >> owes:`, over `SystemStdio class >> owes:`), with each message and while it waits for a work, and the stop, its
  phase and its 5 s, begins at none (`Inbox::ended`). It says none for a work that stands still, which nobody asks by a ping any
  more, and an endpoint that says nothing for a minute is stuck. An evaluation of a workspace is among what is not done
  (`McpEndpoint >> finishCalls`). The parent answers what the stop cut off (`tell_unanswered`). One left idle without beginning it —
  every line answered, no host work or collection — is killed as a hung one after the watchdog's
  `stop` (5 s), so that no idle image outlives its client holding the project's lock. A signal
  meanwhile ends evaluations and runs of tests at once, and lets what writes go on as long as there is progress within 5 s
  (WS-K63); the image hears of it as the answer to `owes:` (`Haste`). A second one ends everything. A client that
  is gone without a signal counts as one: the parent looks every second whether its output is still read (`reader_gone`).

### Streamable HTTP

`manytalk serve --mcp` routes `/mcp` beside the page and `/ws` on the one listener actor: each request is a connection task,
and the endpoint's carrier `McpHttp` takes the messages from an inbox
([the routes, the checks and the replies](web-server-and-sessions.md#the-mcp-endpoint-at-mcp)).

- **One image.** This endpoint runs in the image that `serve` runs, on the parallel executor with compiled code; the one of
  `mcp` runs on the reference executor ([part 2](processes-and-scheduler.md#executors-and-workers)).
- **The carrier** runs in the process that `serve` re-armed after its setup doit, as `manytalk mcp`'s does. The endpoint
  stays transport-free, told only which message ends an exchange and which call its client gave up.
- **The front's duties.** The front holds the project's lock under `--project --mcp`, and a watcher thread that, once `SIGINT`,
  `SIGTERM` or `SIGHUP` has set the flag of the signal handler, removes the token files and ends the process as the signal
  would have.
- **Leftover tokens.** Each token file's holder is recorded in the default token directory: a file the server holds the
  system's lock on, which goes with the process however it ends, and a record naming the token file. Every start, and
  `manytalk mcp header`, removes the files a kill or a crash left (`token_holders`).

## The change journal and recovery

### The change journal's seam

Every change made through the tools and the package manager, every evaluation and every change
record passes one seam, `ChangeJournal record:` (ADR-035 J.9; WS-MC1a):

- `PackageManager`'s turn records each change in apply order, under a sequence number of its own;
- the session records the files its writer wrote for it under that number (the writer's turns ask
  the manager, so the manager's turn cannot wait on it), and every evaluation with its source and
  outcome, after each choice that somebody made while it waited at an error (`#choice`, D243), and every test run with its
  selection and counts (`#testRun`);
- the endpoint records each change record the tools did not make, and a gap entry for any its feed
  missed;
- every reply waits for its entries.

**The files**, under the project's `build/journal/`, for the session and the four before it (`previous/1` to `previous/4`):

| File | What it holds |
|---|---|
| `journal.jsonl` | a JSON object a line, in the order of `seq`, each with its `kind`, `time`, `session`, `unit`, `epoch`, `workspace`, `writer` and, if the workspace has one, `client` |
| `writes` | the hash and the path of each source file that the image began to write after the last unit, noted before the write, and with a `-` once more if that write failed. A process that ends right after it has no line of the file in the journal yet, and the recovery would take it for a hand edit |
| `units/<n>.json` | the manifest of a closed unit: each Tonel file of the sources root with its SHA-256 and its size |
| `store/<hash>`, `store/pack-<hash>` | the content of each such file and of every file that was replaced, once: a single new one in a file of its own, several new ones in one pack |

| `kind` | One line for |
|---|---|
| `codeChange`, then `filesWritten` | a change made with the tools: the `change` with its source, and `prior`, the state that it found; the files that it wrote, with their hashes |
| `installed` | a change that an evaluation made, in no file |
| `evaluation`, `choice`, `testRun` | the source, the outcome and the first 1 000 characters of the result; an answer to an error that waited; the selection and the counts |
| `gap` | changes that no record announced |
| `unitClosed`, `stop`, `journalClosed` | a unit's end with its `label` and `intents`; the clean stop, whose absence makes the next start recover; the cap of 256 MiB, after which the session goes on without a journal |

The directory is its owner's alone (0700, files 0600; on Windows the access of a directory in the profile, or no journal). A
reader takes it as untrusted data and stops at the first line that it does not know, so an older version recovers nothing
behind a newer one's kind of line.

**Primitives announce themselves** (ADR-035 K.2; WS-MV1). What an evaluation changes through a
code-modification primitive's own selector (`primAt:put:`, `primRemoveKey:`,
`primAddSelector:withMethod:`, `primRemoveSelector:`, `primDefine:`, `primBind`, `primUpdate:`,
`ValueClass primNamed:…`) announces itself and is an `#installed` entry.

- The private primitive methods those selectors wrap change code unannounced only in the build's
  load step or for the code-modifying classes' methods, and announce when anything else sends
  them.
- A primitive method a program compiles under its own name is the notifier's backstop's, reported
  as a gap at the next flush. A change that is under way is none: the announcing methods tell the
  notifier when one begins and ends (`SystemChangeNotifier changing:during:`). And recovery still
  lists an evaluation whose epochs no entry covers.

### Recovery

Snapshots and the change journal recover a session (ADR-035 J; D122; WS-RJ1):

- **The recorder.** Under a project the endpoint installs a recorder actor, `McpJournal`, which
  appends each entry of the seam as one line of `build/journal/journal.jsonl` through the host's
  confined `fileAppend`, before the call that made it is answered.
- **Units.** A unit closes at a quiet point after an end intent (`checkpoint`; the plugin's hooks
  as hints). The sources writer takes its snapshot in its own turn — every Tonel file hashed into
  a content store and a manifest per unit — and the journal records the close. What changes by hand between two units holds up each
  save until it is taken in, but not in a folder without a `package.st`: no build reads that, and `image_info` lists its files as `filesNotRead`.
- **Recovery at a start.** The host's half (`crates/manytalk/src/journal.rs`) reads the journal as
  untrusted data at a start that finds a session without its clean stop. It restores the image's
  own writes since the last unit from the store and builds the image. The image installs again the
  methods evaluations installed and offers what followed (`replay_entry`, `replay_unit`, each
  checked against its target's prior state). A line that the host doesn't know ends the reading. It is set aside with what
  follows, and `image_info` tells how many lines lie where.
- **What is held.** Before a manifest names a content, the content is on the device. Forcing one takes some milliseconds, so many new
  ones go into one file that is forced once (`journal/store.rs`): 20,000 source files take a second or two. Whatever lies in the store counts
  only if it was read and has its hash, and of a torn pack what is whole counts. What can't be read is never removed, and each start names it; nor is
  anything while a kept manifest can't be read. A unit is put back whole or not at all: each new content is beside its file before the first name
  changes, and what was there comes back if one fails.
- **What somebody edited.** A file that differs from the unit, and that the image has not written, is somebody's, and
  stays. The files of one change belong together, for a method that moves is taken out of one and put into another, and so do the files
  of one class. If one of them is somebody's, the others stay as well (`Journal::hands`). Their changes are offered
  all the same, with a mark (`filesStayed`), for a part may have got into no file. Of a change that was interrupted, no line names the files: together
  are those that the image had begun to write. The start says on standard error and in the report (`told`) what stays and why,
  and which change was interrupted. Whoever edits a file by hand to the very bytes that an interrupted write was to make
  can't be told from the image, and there the files go back.
- **Rewind.** The host follows every write into the sources root, so that a comparison before each
  call finds files that no longer match — Claude Code's rewind. `rewind_image` rebuilds the image
  from a unit's files in the same process, the channel kept. The objects of the image before are
  gone with what was stored in them, and the answer says so: a replay brings back code alone.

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

- **What registers.** A read that names a workspace: `method_source` the method, `describe_class` the class's header, comment
  and protocols, `list_classes` the package's classes, `list_packages` the packages, `implementors`, `senders` and
  `class_references` their lists, `export_tonel` the whole class or package. A write registers its target, `watch` what it is
  given. An evaluation, a test run and an inspection register nothing.
- **Notices.** Each MCP workspace is a `CodeDependent` whose queue the endpoint drains into its
  pending notices. A read naming the workspace registers what it read from the stream's `seq`
  before it, a write its target.
- **Delivery.** A reply to a call naming the workspace heads its notices, which delivers them, in
  batches within what Claude Code keeps whole (an error reply's 9 500 characters, a success's
  45 000).
- **Many files at once.** Of more than 30 files that differ on disk the `SourcesWriter` marks each change
  (`SystemChange >> isOneOfMany`) and numbers each file's difference and return (`filesOnDisk`). The registry tells a
  workspace of them without a gap mark, and the endpoint makes one notice of all that is new to it, as the files are then
  (`tellDiskTo:`). So the polls that compare the next sixteen files have nothing new to tell. More than 30 changes that
  the image took in from files become one notice too (`gatherTakenIn:`), with the number of those for which the workspace's queue had no
  room. The endpoint's own feed of change records has room for 1 024: while it waits for a work, it takes them off and handles them
  after it (`keepChanges`).
- **Who doesn't answer.** What the endpoint asks an actor, a service or the host for goes through `asking:do:ifFailed:`: a line in the log,
  and what follows says that it isn't known. A package nobody can look up is not absent, files nobody could compare count as changed, and a read that
  could not be registered is told to the workspace.
- **The gate.** Before a call that changes or runs code the endpoint flushes the notifier and
  refuses the call with `dependenciesChanged` while any notice is undelivered. What only differs on disk doesn't hold
  `adopt_changes`, which shows it to the user.
- **Watching.** The watch task, an `McpTask` too, completes when the workspace has a notice, its
  result delivering nothing; `notices` counts a client's workspaces' notices for the plugin's
  prompt hook.
- **Low space** (ADR-032 E.11.10; D200; WS-LS4). The endpoint registers its process with the heap's low-space level changes
  (`RuntimeDiagnostics watchLowSpace`, in `serveInbox:`); each round compares their count (`lowSpaceChanges`,
  allocation-free, which `probe:` reads too) with the one it handled last and tells every open workspace the present state:
  its undelivered `lowSpace` notice gives way to one of the present state, none where the state is the one it was last
  delivered (`McpWorkspace >> lowSpaceTold`, set by `deliver:`); it is kept beyond the workspace's notice limit, one at most.
  Such a notice never holds a call (`hasGatingNotices`), completes a watch task and is counted; a workspace opened in low
  space is told with its first reply; `image_info` carries `lowSpace`. A browser tab's pump pushes `system.lowSpace` at each
  change and `session.attached` carries a state that is not normal (`ToolSession >> pushLowSpaceIfChanged`,
  `lowSpaceAtAttach`); the page shows a banner (`#low-space-notice`). Both read the heap through a seam the tests stub
  (`stubLowSpace:`).

A notice has the method's new source up to 2 000 characters, or the class's or package's definition. What does not fit
into a reply waits for the next one, and a hundred wait at most; then one says to read everything again.

**Who is one writer** (D144, D146). All tabs of the page are the writer `browser`; what changed on disk is `disk`. An MCP
workspace's writer is, in this order: the name that the server was started with (`--writer`, the plugin's option, `ClaudeMCP`
by default), if its opener gave a session of Claude Code; that session (`client`, a UUID); the workspace itself. `client` is
an argument, so the agent could pass another's. Over standard input and output the endpoint binds a workspace to the session
that the plugin's prompt hook reports, which Claude Code fills in itself: a forked session that passes its parent's is told
`clientRefused` and is a writer of its own. This guards against mistakes and not against intent. The journal keeps the name,
so a change stays its writer's across a restart. What stays the workspace's alone are its notices, the gate and its bases.

**Other writers' code.** A workspace's evaluation cannot install or remove another writer's method: the install point refuses
it (`CodeChangeConflict`, from the notifier's record of each method's last writer; what the build loaded and nobody has
changed is the image's own, and refused as well). Nor can it rebind the change journal's writer or origin to pose as another
(`ChangeJournalBinding`). The class-level and global changes of a workspace's evaluation are checked as its method installs
are (the notifier keeps each name's last writer). A method's last writer is whoever wrote its source: not who changed the
header of its class, gave a variable another name that came into it (`#rewritten` in the class's record), rewound the
image, or had an entry of the journal made again. The methods that come with a class's definition, new version or change
belong to whoever sent them; the class's one record names them (`SystemChange newMethods`). The notifier and the endpoint
(`noteWriterOf:`) hold to the same rule, and after a restart so does the journal's reader (`last_writers`).

**Bases.** Every write carries a base: the target's kind, the epoch it was read at and the image's
hash of its text. It is checked against the target now and against the endpoint's record of each
target's latest writer, which the endpoint's change feed keeps and the change journal restores at
a start. The package manager's turn checks it again against the state the write read before its
check (`PackageManager class >> expectationOf:`, the expectation list the class pane's base uses
too).

**What a person reads.** A workspace has a handle for the calls and the records, and a number, its session's, which
is its name for people: in the text of an approval, and in every view of the page, *Claude, workspace 5*
(`originLabel`, over [`server.workspaces`](web-protocol.md#the-server)). That text tells the time of the other change as a span
(`McpTask class >> agoOf:now:`), for the image knows no time zone; texts for an agent have UTC.

**Approval.** A write whose target's latest writer is another asks the user by MCP elicitation,
in the form the client's era supports:

- 2026-07-28's `input_required` with a `requestState` naming a record of the endpoint's
  (`McpApproval`, single-use, ten minutes);
- the legacy era's `elicitation/create` request on the call's stream;
- an approval task (`McpTask`, the tasks extension's `tasks/get`, `tasks/update`,
  `tasks/cancel`).

**The grant.** For a workspace whose opener gave a session, the question has a third choice: replace, and don't ask again
(D145). It holds for the writer until its last workspace closes, until **Revoke** in the page, or until the image starts
anew, for a grant is never restored. It opens neither the gate nor the image's own code. `--approval task` answers a write as
an MCP task instead of asking on the call, and the workspace's other writes are refused `awaitingApproval` meanwhile.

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
  (`SystemChange class >> isPlainData:`). Whom they let do what, and whose name a change gets, hangs on the sender, whom the runtime names
  (`ChangeJournal writerOfSender`, `isSentByWorkspaceEvaluation`; ADR-017), not on an argument or on the way the message came:
  `PackageManager` judges an evaluation's change in its own turn (`applyForEvaluation:`), and so do the notifier, the journal's recorder and the listener.
  The notifier drops what an evaluation sends it past `notify:` (`ChangeJournal announcement`), and the endpoint notes an evaluation as a target's last
  writer only where the notifier does (`keysOf:writtenBy:`).
- What crosses back into the endpoint, a tab or the Transcript is a String.

**Values of objects** go over MCP on the user's yes alone (§28.3, D274), whoever wrote the class. `lossesOf:in:` counts them before `define_class` asks, and
the approval has each variable with its number among its targets (`McpApproval >> losses`), beside another writer's code if there is any, so
that one dialog asks for both. The change is made with the numbers of the yes (`agreed`), which the event compares with the objects; the call's
`removed` only says that the model knows, and without it nobody is asked. More objects by then, and the user is asked again. A replay can't ask: it is refused, and says how to make the change with `define_class`. `adopt_changes` has them
from `code.loadFromDisk`'s `check`. A standing grant covers code, never values. An evaluation's `ClassUpdate` that would take any is refused with
`CodeChangeConflict`, and the sentence names `define_class` (`lossesOfEvaluation:`); so is its `Behavior primReshape:` (`lossesOfEvaluationIn:`).

**A rewind** (`rewind_image`) asks where somebody else has changed code since the unit: `othersSinceUnit:force:` reads it off the record of latest writers,
by the change's number that the unit noted when it closed. It asks too where a tab has evaluated anything in this image, for what that made in
memory goes and no record tells of it: the listener's board counts what the tabs begin (`ApprovalBoard >> tabEvaluations`). The approval (`#rewind`) is
bound to these changes, to that count and to the unit. And it asks while a program in the image listens on a port, an evaluation of Claude's own too, since
people may have put data into it (`serversOfPrograms`, of `NetListener openPorts` all but the browser tools' port); the yes is for these ports. `force` passes it only where nobody can be asked now: no dialog, and no page that is open
(`showsApprovals`).

### Files on disk and a second process

What changes on disk reaches the stream as records of the writer `disk`, which the registry delivers to the views and
workspaces that registered the target; a change of such a target is refused until it is taken in, by the page's Load from
disk… or the endpoint's `adopt_changes` after the user's approval. Where a class header among them would take values from objects, or has a
new variable in the place of another, something has to be said before anything is taken in: the page asks in the dialog
(`#askLoad`, with the questions of Save), and the tool is refused with the words to send, before it asks for the approval
(`code.loadFromDisk`'s `check`). The approval names each file up to fifty. Beyond that it names what goes, what loses something and what replaces a change of the image's
(`McpEndpoint >> graveKinds`), and counts the rest by package. A file whose method gets a variable's new name by itself, and that has another change on disk, is taken in with the
header or neither is (`DiskHeaders >> newNames`). One process writes a project, and a second serves it
read-only (`Floor`: no journal, an image of its own, every write refused) until it can take writing over. Both are in part 11:
[files that change outside the image](web-server-and-sessions.md#files-that-change-outside-the-image) and
[a second process](web-server-and-sessions.md#a-second-process).

## The Claude Code plugin

The plugin is nothing of the runtime (ADR-035 H; WS-CC1). `claude-code/` is a marketplace of one
plugin, `manytalk`, whose server `image` is `manytalk mcp --project` for the session's project,
with six skills and the evals, shipped in the release archive.

- **Held to the release** by `tools/plugin_check.py` in `scripts/check.sh`: the manifests at the
  workspace's version; the tools the skills and the guide name in the image's table
  (`manytalk mcp --list-tools`); what is rendered from it (the workflow skill's
  `references/tools.md`, and each tool's arguments in [the reference for people](../../use/claude-code/tools.md), whose errors are
  compared with those that the sources send); the skills' examples evaluated, those made of tool calls against a server; the
  server's instructions within their bound ([the plugin's parts and its check](../../maintain/claude-code-plugin.md)).
- **Options** — the binary, the watch task and `browser` (WS-CC3) — reach the binary as flags its
  `.mcp.json` always passes, a placeholder left unexpanded read as off.
- **Checkouts.** A checkout's binary finds the checkout's corpus for a project
  (`session::find_corpus`), so the plugin's entry serves a checkout's binary too.
