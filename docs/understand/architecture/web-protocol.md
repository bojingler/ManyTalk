# 12. The tools' protocol

**Modules:** `corpus/Web-Tools/ToolSession.class.st` · `corpus/Web-Tools/ToolEvaluator.class.st` ·
`corpus/Web-Tools/EvaluationQuestion.class.st` · `corpus/Web-Tools/EvaluationWait.class.st` · `web/app.js`

What the page and the image say to each other over the WebSocket, message by message. Whoever writes another client works
from this page. How the server takes a connection and what a session is made of stands in [part
11](web-server-and-sessions.md); what the operations do with the code, in [part 10](web-tools-and-mcp.md); what the page
makes of them for its user, under [Web tools](../../use/web-tools.md). The design records of each operation are listed [with
the tools' development](../../maintain/web-tools.md#records).

- [One connection](#one-connection): requests, replies, events, the order of answers, [error tags](#error-tags)
- [The session](#the-session) · [Evaluating](#evaluating) · [Tests](#tests) · [The transcript](#the-transcript)
- [Reading code](#reading-code) · [Changing code](#changing-code) · [Files on disk](#files-on-disk) · [The
  changes](#the-changes) · [The approvals](#the-approvals) · [The activity](#the-activity)
- [Objects](#objects) · [Actors and regions of the session](#actors-and-regions-of-the-session) · [Diagnostics](#diagnostics) ·
  [The system](#the-system) · [The server](#the-server)
- [Where it is implemented](#where-it-is-implemented), with a table of the page's elements

In the tables, `name?` is an argument or a field that may be missing. The keys of an object come in no particular order.

## One connection

A client opens `ws://127.0.0.1:<port>/ws?token=<token>&session=<id>` with the page's token and, if it has one, the id of its
session ([how the server takes it](web-server-and-sessions.md#the-routes)). Everything after that is text frames that each
hold one JSON object.

```text
→ { "id": 1, "op": "eval.evaluate", "args": { "source": "Transcript show: 'hi'. 3 + 4" } }
← { "id": 1, "result": { "printString": "7", "className": "SmallInteger" } }
← { "event": "transcript.output", "data": { "text": "hi" } }

→ { "id": 2, "op": "code.class", "args": { "name": "Nope" } }
← { "id": 2, "error": { "tag": "notFound", "text": "no class named Nope" } }
```

- A **request** has an `id` that the client chooses, an operation `op`, and `args`, which may be missing.
- Its **reply** has the same `id` and either `result` or `error`. An error has a `tag` for programs and a `text` for people,
  and for some tags more.
- An **event** has no `id`. The server sends it by itself. The first one on every connection is
  [`session.attached`](#the-session).

**The order of answers.** Nine operations read or make the objects of the session's evaluations, and are answered one after
the other, in the order in which they came: `eval.evaluate`, `test.run`, `inspect.object`, `inspect.fields`,
`inspect.elements`, `inspect.id`, `inspect.release`, `diag.owner` and `lifecycle.regions`. They wait for a running
evaluation. Every other operation is answered at once, an evaluation running or not. So a client has to match replies by
their `id`, and an event may come before or after the reply of the request that caused it.

Binary frames are ignored, pings are answered, and a close frame is answered and ends the connection, not the session.

**Names of the operations.** What an application could not learn through the language itself is a `diag.*` operation, and the
page shows it under *diagnostics* (§31): observations of the implementation, on which no program should decide.

| Names | What they do |
|---|---|
| `session.*`, `server.*` | the connection's session, and the server itself |
| `eval.*`, `test.*`, `transcript.*` | evaluate, run tests, hear the program's output |
| `code.*`, `changes.*`, `approvals.*` | read and change code, and hear of changes and questions |
| `inspect.*`, `lifecycle.*` | what this session may know of its own objects, actors and regions |
| `diag.*`, `activity.*`, `system.*` | observe the whole image; collect garbage and set the collector |

**Records of the runtime.** The `diag.*` operations answer records that the runtime makes. A client must expect more fields
than are described here: an element that a later runtime appends to a record comes as `field<n>`, in `diag.grants`' `ledger`
as `count<n>`, until it has a name. A value that is neither null, a Boolean, a number, a text nor a list of these comes as
its class's name in angle brackets, `"<Foo>"`, and never as its print string, for these answers reveal no contents. The page
shows an unknown field in a column of its own.

### Error tags

| Tag | More fields | When |
|---|---|---|
| `badRequest` | | no JSON object, `op` no text, `args` no object, an argument missing or of the wrong kind. `id` is null if there was none |
| `unknownOperation` | | no operation of this name |
| `notFound` | | the package, class, selector, handle, process or number that the request names is not there |
| `unavailable` | | the operation needs something that this session or image does not have: a listener, a sources root, the sources |
| `refused` | `reason`, `properties?`, `classification?`, `removed?` | the image refuses it before anything has happened. `reason` is the class of the exception, `kernel` under a project, or null for a rule of the package manager |
| `compileFailed` | `line`, `column` | a method or a class header does not read. Both are null where the message names no place |
| `stale` | [by operation](#bases-nothing-is-overwritten-unseen) | somebody else changed or made the target meanwhile |
| `conflict` | `files` | the target's file changed on disk; [load it first](#files-on-disk) |
| `readOnly` | | this server serves the project read-only |
| `evaluationFailed` | `stack`, `warnings?`, `note?` | the evaluation ended with an error |
| `evaluationCancelled` | `stillRunning?`, `failure?` | the evaluation was cancelled |
| `evaluatorBusy` | `stillRunning` | a cancelled evaluation has not ended yet |
| `evaluationWaiting` | `waiting` | an evaluation waits at its error, and the operation needs the evaluator |
| `evaluationNotWaiting` | `waiting?` | `eval.choose` for an evaluation that does not wait, or no more |
| `notReadable` | `reason`, `className` | the session may not read the object (§28.2) |
| `ownConnection` | | a session does not cancel its own connection |
| `answered` | | another tab has answered the approval |

## The session

`session.attached` is the first frame of a connection:

```text
← { "event": "session.attached", "data": { "session": "<32 hex digits>", "number": 3, "resumed": true, "evaluating": true,
      "evaluator": "session 3 evaluations", "graceMillis": 60000, "role": "tab", "readOnly": null, "lowSpace": null } }
```

| Field | What it says |
|---|---|
| `session` | the session's id. The client keeps it, presents it when it connects again, and never shows or logs it |
| `number` | the session's number, counted from 1, by which the page and the process names call it |
| `resumed` | whether this is a session that existed: a reload, a reconnection, a takeover |
| `evaluating` | whether an evaluation of the session runs. Its outcome comes as [`eval.completed`](#evaluating) |
| `evaluator` | the name of the actor that evaluates for the session |
| `graceMillis` | how long the session outlives its connection |
| `role` | `tab`, or `mcp` for an agent's workspace |
| `readOnly` | who writes the project, as a sentence, when this server serves it read-only; otherwise null |
| `lowSpace` | the reading of `system.lowSpace` below when the heap is not `normal`; otherwise null |
| `waiting?`, `purpose?` | only while an evaluation [waits at its error](#an-evaluation-that-waits-at-its-error) |

| Event | Data | When |
|---|---|---|
| `session.takenOver` | `{ number }` | the last frame of a connection whose session a newer connection took over by presenting its id. A client does not reconnect by itself after it |
| `session.floor` | `{ readOnly, before, setAside }` | who writes the project has changed. `readOnly` is null once this server writes, otherwise the process that writes now; `before` is the one before. `setAside` names the folder of the change journal that was put aside because the writer before ended without its stop; otherwise null |
| `system.lowSpace` | `{ state, episodes, criticals, liveWords, boundWords, lowestRoomWords }` | the level of the heap changed: `state` is `normal`, `low` or `critical`. Only tabs hear it; an agent is told by the MCP endpoint |

`session.ping {}` answers `"pong"`.

## Evaluating

`eval.evaluate { source, purpose?, arguments?, printLimit?, waitAtError? }` evaluates a Smalltalk text in a turn of the
session's evaluator and answers its last value:

| Argument | Meaning |
|---|---|
| `source` | the text |
| `purpose` | any text. The session hands it back with the outcome if that arrives as an event. The page sends `do`, `print` or `inspect` |
| `arguments` | handles of [inspected objects](#objects). The source then answers a block, which is given these objects: `[ :shape \| shape area ]`. A handle that names nothing is `notFound`, a source that answers no block for so many arguments `evaluationFailed` |
| `printLimit` | the longest print string wanted, in characters |
| `waitAtError` | whether the evaluation [waits at an error](#an-evaluation-that-waits-at-its-error) instead of ending; false if missing |

The result:

| Field | Meaning |
|---|---|
| `printString` | what the value says of itself. An Integer of more than 100,000 digits is told by their number, *an Integer of about 1,204,120 digits*, for printing it can take hours in which no cancellation is heard; inside another object it is printed whole |
| `className` | the name of its class |
| `object?` | its handle, under which the [`inspect.*`](#objects) operations read it. Missing for a small Integer, a Character, true, false and nil, which have no state |
| `printStringSize?` | the whole length, where `printLimit` cut the text. The text then ends with how much is missing |
| `warnings?` | what the compiler warns of: a list of texts, `line 1:19: the block of #future captures the var cell n without a snapshot …`. The evaluation runs all the same |

A session keeps the regions and the actors that its evaluations answer as well, for
[`lifecycle.*`](#actors-and-regions-of-the-session).

**A failure** is the error `evaluationFailed`. Its `text` is the exception's class and message, `Error: hi`, or its
description alone where it has no message of its own. A source that does not compile fails so too:
`CompilationError: 1:4: expression expected, …`. Its `stack` is the logical stack at the signal, the innermost activation
first, 64 at most:

```text
→ { "id": 3, "op": "eval.evaluate", "args": { "source": "#(7) do: [ :x | x / 0 ]" } }
← { "id": 3, "error": { "tag": "evaluationFailed", "text": "division by zero", "stack": [
      { "className": "SmallInteger", "selector": "/", "isBlock": false, "source": … },
      { "className": "UndefinedObject", "selector": "DoIt", "isBlock": true,
        "source": { "line": 1, "text": "#(7) do: [ :x | x / 0 ]", "from": 17, "to": 21 } },
      { "className": "LiteralArray", "selector": "do:", "isBlock": false, "source": … },
      { "className": "UndefinedObject", "selector": "DoIt", "isBlock": false, "source": … } ] } }
```

Each entry has the class of the receiver (`Foo class` for a class-side method), the selector of the method, a block's home
method's, and whether it is a block's. The frames of the session itself are left out, and no argument, temporary or receiver
is shown.

`source?` tells where the activation is (§28.1; `Context >> sourceRange`): the number of the line, in the method's source or the evaluated
text, in which the expression begins that it evaluates, that line without the white space around it, and the expression's first and last character
in it, from 1. Of a line of more than 160 characters it is a part. It isn't there where nobody can tell. For a place the method is compiled again,
each once for a stack and at most 10,000 characters in all, which takes about a tenth of a second; a frame whose method doesn't fit in has
`sourceLeftOut: true` in its place, and a shorter one further out may still have its line.

**An outcome that the asking connection does not hear**, because it closed meanwhile, goes to the session's next connection as
`eval.completed { result | error, purpose }`.

### Cancelling

[`server.cancelEvaluation`](#the-server) stops an evaluation or a test run at its next send, backward jump or wait. Its reply
is the error `evaluationCancelled`, and the session and its objects go on. If an error came up in a cleanup after the cancel,
`failure` has its text.

A cleanup (`ensure:`) that has begun can't be cut off (§8.3). An evaluation also goes on if it handles the failure of a task
scope, a parallel collection or a transaction that took the cancellation's place (§8.7, §8.9). When five seconds have passed
without an end, the session answers by itself, once:

```text
← { "id": 9, "error": { "tag": "evaluationCancelled", "text": "the evaluation was asked to stop, but is still running as process 41 (session 3 evaluations), …",
                        "stillRunning": [ { "pid": 41, "process": "session 3 evaluations" } ] } }
```

Until the process ends, the nine operations that need the evaluator are refused with `evaluatorBusy`, those that were already
waiting too. Every other one is answered. Another `server.cancelEvaluation` asks it again to stop, which has no effect on a
cleanup. Then the session evaluates again by itself, and the evaluation's own answer is dropped. The change journal has it as
`cancelled`, with the text of an error that came up in a cleanup. A session that has lost its connection does not wait for
such a process.

### An evaluation that waits at its error

With `waitAtError` true, an evaluation does not end at an error that leaves a choice. Its reply says that it waits, and
`eval.choose` says how it goes on:

```text
→ { "id": 11, "op": "eval.evaluate", "args": { "waitAtError": true,
      "source": "[ #(3 0) collect: [ :each | 6 / each ] ] withRestart: #skip report: 'Answer nothing' do: [ #() ]" } }
← { "id": 11, "result": { "waiting": {
      "number": 1, "text": "division by zero",
      "stack": [ { "className": "SmallInteger", "selector": "/", "isBlock": false }, … ],
      "restarts": [ { "name": "skip", "text": "Answer nothing", "parameterCount": 0 } ],
      "resumable": true, "sendAgain": false, "borrows": 0, "secondsLeft": 600 } } }

→ { "id": 12, "op": "eval.choose", "args": { "number": 1, "choice": "value", "sources": [ "7" ] } }
← { "id": 12, "result": { "printString": "#(2 7)", "className": "Array", "object": 1 } }
```

The evaluation has not left the place of the error: nothing is unwound, and its own process carries out what is chosen.

| Field of `waiting` | Meaning |
|---|---|
| `number` | what `eval.choose` names. Each wait of a session has its own |
| `text`, `stack` | those of `evaluationFailed` |
| `restarts` | the restarts around the error, the innermost first, 32 at most, each `{ name, text, parameterCount }`; `text` may be null |
| `restartsOmitted?` | how many more there are. They can't be chosen |
| `resumable` | whether a value can take the place of what failed, as for a division by zero or a message that was not understood. `Error signal:` is not resumable |
| `sendAgain` | whether the message can be sent again: the receiver's class has no method for it. Define the method first; browsing and saving go on meanwhile. An object keeps the class it has, so a method of a new version of that class does not reach it |
| `borrows` | how much the evaluation has lent to parallel work of its own that hasn't ended. That work keeps it, and everybody else who uses it gets `AccessSuspended` |
| `secondsLeft` | the time after which the evaluation gives up by itself |
| `note?` | there when the image's time limit is no usable number |

`eval.choose { number, choice, restart?, sources?, handles? }`:

| `choice` | What happens | Arguments |
|---|---|---|
| `restart` | the restart named `restart` runs, and its block's value is that of its `withRestart:do:` | as many as its `parameterCount` |
| `value` | the value takes the place of what failed | one |
| `sendAgain` | the message is sent once more, to the same receiver | none |
| `giveUp` | the evaluation ends as it does without `waitAtError` | none |

An argument is typed in, or is an object that the session holds. `sources` has literals, each of a number or of a String as
Smalltalk writes them: `42`, `-1.5`, `'a text'`. They are read and never evaluated, so a name or an expression is refused,
and nobody looks at a variable of the program that stands still. `handles` has handles. Where both are used, null keeps the
place of the other: `"sources": [ "42", null ], "handles": [ null, 3 ]`.

The reply to `eval.choose` is the evaluation's next one: its value, its failure, or `waiting` again, under a new number, when
it meets another error. An evaluation waits 20 times at most. At the next error it ends, and `note` in its `evaluationFailed`
says so.

An error that is answered while the evaluation waits, to `eval.choose` or to another request, has `waiting` beside `tag` and
`text`, with the seconds that are left then. So a client that lost the first reply can still choose.

A choice that does not fit is a `badRequest`, and the evaluation waits as before: an unknown restart, a wrong number of
arguments, a value for an error that takes none, a handle that names nothing. A choice that comes too late is
`evaluationNotWaiting`. Only the session that evaluates can choose.

**What ends a wait.** Exactly one of these does, whichever comes first:

- a choice that fits;
- the time. It is a global of the image, 600 seconds unless it is set: `Smalltalk at: #EvaluationWaitSeconds put: 1800` in
  the workspace. An assignment, `EvaluationWaitSeconds := 1800`, is an `ImmutableError`, as for every global. A whole number
  from 1 to 86,400 counts. With anything else the wait lasts 600 seconds, and `note` says so. The global is read when a wait
  begins, and a new value lives as long as the image runs;
- a cancel (`server.cancelEvaluation`), also in a cleanup block, and the end of the server;
- a client that has gone and has not come back within `graceMillis`.

The evaluation then gives up, or is cancelled. Its request has had its reply, so the end arrives as `eval.completed`. An
evaluation gives up once: a cleanup block that fails on its way out asks nobody any more.

**An error with nothing to choose** ends the evaluation at once: no restart, not resumable, no message to send again.

**Inside a transaction** the handlers of the program are asked as always, with the transaction in progress, and what they
resume keeps its work (§18.1). What none of them takes leaves the transaction, and its work is undone before anybody outside
is asked, the client included (§18.2). So when the question comes the work is gone, the error is not resumable, and
the restarts outside the transaction are all there is to choose.

**An error in the body of a task scope** has ended the scope when the question comes: its children have settled, and what
there is to choose are the restarts outside it. Nothing is undone.

**While it waits**, the nine operations that need the evaluator are refused with `evaluationWaiting`, those that were queued
behind the evaluation too. What was sent before it has run and is answered as always. The session answers everything else,
and no worker is held. After a reload `session.attached` has `waiting` and `purpose`, and the client can choose. A wait that
begins, or goes on, after the client that asked has gone reaches the next one as the event
`eval.waiting { waiting, purpose }`.

Each choice that is taken is a line of the change journal, of the kind `choice`, with what was chosen and the text of the
error. The evaluation's own line follows when it ends. A version of ManyTalk that does not know this kind
stops reading the journal at such a line, and recovers nothing after it.

The page counts the time down by itself. While it has no connection it shows no time, and after `graceMillis` it says that
the evaluation has given up. Over MCP an agent asks for such an evaluation with `evaluate` and answers with
`answer_evaluation` ([Claude Code](../../use/claude-code/tools.md#answer_evaluation)). It belongs to the agent's workspace:
the page shows it among the processes and can cancel it, and cannot choose for it.

## Tests

`test.run { package?, class?, selector?, kernel?, timeoutMillis? }` runs SUnit tests in the living image, in a turn of the
evaluator, so that a cancel ends it as it ends an evaluation. The page has no view for it; the MCP tool `run_tests` is its
client.

| Argument | Meaning |
|---|---|
| none | the test classes of the application's packages. Without a project there are none, and a `note` says so |
| `package`, `class` | the tests of this package or this class, one of the kernel's too |
| `selector` | this test method alone, of the classes selected |
| `kernel` | true adds every test class of the kernel to the default |
| `timeoutMillis` | the time that each test has; 10,000 if missing |

```text
→ { "id": 4, "op": "test.run", "args": { "class": "ShapeTest" } }
← { "id": 4, "result": { "passed": 2, "failed": 1, "errors": 0, "skipped": 0, "selected": 3, "listed": 3, "unlisted": 0,
      "limitMillis": 10000, "millis": 41, "tests": [
        { "name": "Shapes-Tests.ShapeTest>>testArea", "outcome": "failed", "message": "Expected 12 but was 13",
          "stack": [ "ShapeTest >> testArea" ], "millis": 3 }, … ] } }
```

- `outcome` is `passed`, `failed`, `error` or `skipped`. `message` is the failure's, cut at 1,000 characters. `stack` has the
  frames from which the failure was signalled, the test's own first and the assertion's left out. Both are null for a test
  that passed or was skipped.
- An assertion that failed in a child of the test (a fork, a callback, a future, a transaction) is a `failed` test, and the
  message names the child: `in child 2: Expected 3 but was 4`. The test is an `error` when something else failed beside it.
- A test past its time is an `error` that names the limit, and the run goes on. If it has not ended two seconds after that,
  it is left running: its error names the process, and `stillRunning: [{ test, pid, process }]` in the result lists it, for a
  later test may fail because of what it still does.
- At most 1,000 tests are listed, those that did not pass first. The counts cover every test.
- `manytalk test` is the runner for conformance, in a fresh process for each run. A run here uses the image as it is, with
  its changes and under its executor, and what a test leaves behind stays. Kernel tests may fail here that pass there. A test
  that orders its processes by a schedule is skipped, with the reason, for a schedule would steer every session of the image
  ([how a run is kept apart](web-tools-and-mcp.md#tests-in-the-running-image)).

`notFound` answers a class that is no test class, a package that the image lacks, and a selector that no selected test has.

## The transcript

`transcript.subscribe {}` answers true. From then on each piece of text that any process writes to `Transcript` comes as the
event `transcript.output { text }`, after at most one round of the session's loop, 20 ms. `transcript.unsubscribe {}` ends
it. Text that was written before is not sent again. A session keeps 256 pieces for a client that is slow or away; what comes
beyond that is lost ([the way of a text](web-server-and-sessions.md#the-transcript)).

The runtime's reports of errors that reach no handler in their process arrive here as well, where the user is who started the
work. The first line says how the process ended and with what, the second who receives the error, as far as that is certain
at this moment; whether somebody handles it there, nobody knows yet:

| The process | The first line | The second |
|---|---|---|
| a `future` or a `Task` | `A future ended with ZeroDivide: division by zero` | `(the error arrives where its value is asked for)` |
| a child of a task scope | `A child of a task scope ended with …` | `(the scope receives the error)` |
| a call of a parallel collection's or reduction's block | `A call of a parallel operation's block ended with …` | `(the operation receives the error)` |
| an actor's turn for a `request:` | `A request to an actor ended with …` | `(the error arrives where the reply is asked for)` |
| an actor's turn for a `send:`, and the program itself | `Unhandled …` | none: nobody else learns of it |

The frames follow, the innermost first. The text after the class is the one that was signalled, or the one that `ZeroDivide`,
`MessageNotUnderstood`, `KeyNotFound` and `SubscriptOutOfBounds` make themselves. A class of a program that makes its text in
a `description` or `messageText` of its own is named alone, for the report runs no method. `manytalk run` and
`manytalk test` print the same reports on standard error.

## Reading code

These operations change nothing and are answered at once. A class is addressed by its name. A [retired
version](web-tools-and-mcp.md#classes-definition-the-classifier-and-new-versions), which its name no longer finds, is
addressed by its name and the `identityHash` that `code.classes` answered for it. `side` is `instance`, also if it is
missing, or `class`.

| Operation | Answers |
|---|---|
| `code.packages { from?, limit? }` | `[{ name, classes, kernel? }]` by name: every package of the registry and, as `(unpackaged)`, the classes that belong to none. `kernel` is there under a project. With `from` or `limit`, as the MCP endpoint asks, a page: `{ total, from, limit, packages }` |
| `code.package { name }` | `{ name, requires, comment, temporaries, classVariables, classes, kernel, kernelText?, state }`: the package's record. `kernelText` is the refusal that a change would meet under a project; `state` goes back in a [base](#bases-nothing-is-overwritten-unseen) |
| `code.classes { package, from?, limit? }` | `[{ name, superclass, superclassPackage, kind, category, retired, version, identityHash? }]` by name; under one name first the class that it finds, then the retired versions, the latest first. With `from` or `limit` a page: `{ total, from, limit, classes }` |
| `code.class { name, identityHash? }` | one class, [below](#a-class) |
| `code.protocols { class, side?, identityHash? }` | `[{ name, selectors }]`, both sorted. Methods without a protocol stand under `as yet unclassified` |
| `code.source { class, side?, selector, identityHash? }` | `{ source, category, primitive, pragmas, epoch, generated, retired }`, [below](#a-method) |
| `code.findClass { pattern, limit? }` | `{ pattern, total, limit, classes: [{ name, package, match }] }` |
| `code.implementors { selector, from?, limit? }`, `code.senders { selector, from?, limit? }` | `{ selector, kind, note, total, from, limit, methods }`, [below](#lists-of-methods) |
| `code.references { name, from?, limit? }` | `{ name, total, from, limit, methods, retired?, retiredTotal?, retiredText? }`, [below](#lists-of-methods) |
| `code.export { name }` or `{ package }` | `{ tonel, files: [{ path, tonel }] }`: the class, or every class of the package and its extensions of others, as the files of a project. `tonel` has them all, with an empty line between. With `atMost`, a number of characters, as the MCP endpoint asks, a longer one is the error `tooLong { path }` and ends where it passes that |

### A class

```text
→ { "id": 7, "op": "code.class", "args": { "name": "Fraction" } }
← { "id": 7, "result": { "name": "Fraction", "superclass": "Number", "package": "Kernel-Numbers", "category": "Kernel-Numbers", "kind": "value",
      "comment": "I am …", "instanceVariableNames": [ "numerator", "denominator" ], "classVariableNames": [], "classInstanceVariableNames": [],
      "fields": [ "numerator", "denominator" ], "equalityKey": [ "numerator", "denominator" ], "constraints": {}, "domain": "numeric",
      "definition": "Class {\n\t#name : #Fraction,\n\t#superclass : #Number,\n\t#kind : #value,\n\t…\n}",
      "retired": false, "version": 1, "state": "state:(#class #Fraction 1 …)" } }
```

| Field | Meaning |
|---|---|
| `kind` | `identity`, `value` for a concrete value class, `abstract` for a value class without a descriptor |
| `retired`, `version` | whether its name no longer finds it, and its number among the versions of the name. 1 is the first |
| `identityHash?` | of a retired class: its address |
| `state?` | of a class that its name finds: the parts that decide, for a [base](#bases-nothing-is-overwritten-unseen) |
| `instanceVariableNames` | those that the class itself declares |
| `fields`, `equalityKey`, `constraints`, `domain` | of a value class with a descriptor: every field, the inherited ones first; the fields by which two values are equal; the constraint of each field that has one; and `numeric`, `text`, … or `nominal` |
| `escapeSchema?` | of an exception class with one: `{ tag, delivery, version, fields, omissions, causalLimit, resumption, summary }` |
| `definition` | the Tonel header. Its `#type` is the instances' shape as the image knows it: `#variableByte`, `#variableWord`, `#weak`, `#ephemeron`, `#immediate`, `#compiledMethod`. The image doesn't record whether a pointer class is `#variable`, nor an `#exportDescriber`; the export takes them from the class's file where there is a sources root. Of a value class it has the fields and constraints that the class itself declares, and `#equalityKey` only if the key is not every field |

### A method

`source` is null in an image built with `--no-sources`. `primitive` is the name in its `primitive:` pragma, or null.
`pragmas` is `[{ selector, arguments }]` with the arguments as print strings. `epoch` is the code-modification epoch at the
read, which `code.save` takes back. `generated` is true for the class side's `initializeDeclaredBindings`, which the class's
header derives and nobody saves or removes. `retired` is true if the class is a retired version, which is what a name finds
once its class was removed.

`code.export` reads back exactly through the reader of `manytalk build`, and leaves the generated method out as every file
does. It is `unavailable` in an image without sources.

### Lists of methods

`methods` has `{ class, side, selector, package, protocol }` for each, sorted by class, side and selector, `package` and
`protocol` null for one that went meanwhile. `total` counts them all; `from` is the first wanted, counted from 1, and `limit`
the most, 100 if missing and 1,000 at most.

- **Implementors** are the classes that their names find and whose own methods have the selector. **Senders** are the methods
  whose literals, or those of a block in them, hold it: as a message they send, or as a Symbol they name. A Symbol inside a
  literal Array is data and doesn't count.
- `kind` is `special` for the fourteen selectors that an instruction of their own sends
  (`+ - * / // \\ < > <= >= = ~= == ~~`), `inlined` for those that the compiler compiles in place where a literal block is
  their receiver or argument (`ifTrue:` and its kin, `and:`, `or:`, the `while` loops, `repeat`, `to:do:`, `to:by:do:`, a
  literal block's `value` family and `valueWithArguments:`, and the `ifNil:` family), and `ordinary` otherwise. Sends of the
  first two kinds name no literal, so they are missing among the senders, and `note` says so in a sentence; it is null
  otherwise. Of `==`, `~~`, `~=` and `identityHash` there are no implementors, and `=` and `hash` are methods of identity
  classes alone (§1.7.4).
- **References** are the methods whose literals hold the global binding of the class. A name that is used as a Symbol is
  none. `retired` lists, paged in the same way, the methods still bound to a *removed* class of the name, each with
  `retiredVersion: { name, version, identityHash }`. `retiredText` says that saving such a method again binds it anew;
  nothing does so by itself.

`match` of a class found is `exact`, `prefix`, `capitals` or `substring`, in this order, and by name within each. Capitals:
each part of the pattern that begins with an upper-case letter begins one of the name's humps, in order, those between
skipped; a match from the first hump on comes first. Upper and lower case count alike, an empty pattern finds nothing,
retired versions are never found. `limit` is 50 if missing.

## Changing code

Each of these is one change that the package manager applies or refuses in its turn, so that every check comes before any effect
([the one writer](syntax-sources-image.md#the-one-writer)).

| Operation | Answers |
|---|---|
| `code.save { class, side?, source, category?, epoch? \| absent? }` | `{ selector, category, epoch, warnings }`: compiles and installs a method |
| `code.removeMethod { class, side?, selector }` | `{ epoch }` |
| `code.removeProtocol { class, side?, protocol, selectors? }` | `{ protocol, removed, epoch }`: removes every method of the protocol, in the order of their selectors. `selectors` are the methods that the user confirmed |
| `code.classify { definition, package?, class?, renamed? }` | `{ kind, properties, newVersionPossible, subclasses, text, reason, objects, changes }`: what a header would change. Changes nothing |
| `code.defineClass { package, definition, comment?, methods?, renamed?, removed?, newVersion?, absent? \| base? }` | `{ name, kind, version, epoch, change, package, variables?, objects?, changes?, report?, warnings? }` |
| `code.removeClass { name }` | `{ epoch, retiredReferences, warnings? }`. `retiredReferences` counts the methods that still name the class |
| `code.definePackage { name, requires?, comment? }` | `{ name, epoch }` |
| `code.definePackage { name, redefine: true, requires?, comment?, base? }` | `{ name, epoch, change }`, `change` being `packageChanged` or `noChange`. A missing argument keeps what the record has; null requires nothing, or removes the comment |
| `code.removePackage { name }` | `{ name, epoch }` |

`epoch` is the code-modification epoch after the change. A change of a package doesn't advance it.

**Files.** Under `--sources-dir` and `--project` each reply also has `written`, the files that were rewritten, relative to
the sources root, and `warnings`, a sentence for each file that was not written or has to be deleted by hand. A failed write
never undoes the change in the image. It says that the file and the image differ ([how files are
written](web-server-and-sessions.md#writing-the-sources)).

```text
→ { "id": 11, "op": "code.save", "args": { "class": "Integer", "side": "instance", "source": "double\n\t^ self + self", "category": "arithmetic", "epoch": 1240 } }
← { "id": 11, "result": { "selector": "double", "category": "arithmetic", "epoch": 1241, "warnings": [], "written": [ "Kernel-Numbers/Integer.class.st" ] } }

→ { "id": 12, "op": "code.save", "args": { "class": "Integer", "side": "instance", "source": "double ^", "category": "arithmetic" } }
← { "id": 12, "error": { "tag": "compileFailed", "line": 1, "column": 9, "text": "expression expected, found end of input" } }
```

### Methods

`category` is the protocol; a missing or empty one, null, and `as yet unclassified` are none. The warnings of a save:

- a block literal sent to a boundary operation captures a `var` cell without a snapshot, or `self` of an identity class,
  worded as `eval.evaluate` words its own;
- the whole body is one block, which nothing evaluates, as a source in a Tonel file's brackets compiles;
- a class-side method overrides what the class says of itself: `name`, `class`, `package`, `category`, `comment`, and the
  others of `ToolSession class >> ownStateSelectors`. That is allowed. Only the application's own code sees the override, for
  the tools read and change a class without a message to it.

`refused`, beside what [Under a project](#under-a-project) says: with `reason` `ProtectedSemanticsError` for `=` or `hash` of
a value class (`==`, `~~`, `~=` and `identityHash` don't compile in any class), with `TransactionEffectError` inside a
transaction, and with `reason` null and the property `initializeDeclaredBindings` for the generated method or `retired` for a
method of a retired version.

`code.removeProtocol` refuses a retired version and a protocol that holds the generated method, and answers
`stale { selectors }` when the protocol holds other methods than those confirmed. All of that comes before the first removal.
A method that another writer removed meanwhile is passed over. If a removal is refused once others were made, the error names
them in `removed`, and its text those that stay. `as yet unclassified` are the methods without a protocol. A protocol without
a method exists in a browser tab alone, so it is `notFound`.

### Classes

`code.classify` is the dry run of an edit. `package` is the one that the class is to be in, `class` the class that is edited;
a header that names another one is a rename and refused. `renamed` is as for `code.defineClass`.

| `kind` | Meaning |
|---|---|
| `noChange` | the header is as the class is |
| `ordinary` | the comment, the category, the package under equal policies, or a class variable added. It applies in place |
| `layoutChanging` | the instance variables of an ordinary identity class, and nothing else but what is ordinary. `text` and `changes` say what becomes of them, and name the methods that it concerns. It applies in place, to the class and to the objects that exist (§28.3) |
| `descriptorChanging` | anything else that a class is made of. It is never applied to the class that exists (§28.6.1) |
| `refused` | a rename, `Object` as the superclass, a privileged `#domain`, an unknown package, an `Extension` header, and anything beyond comment and category of a class of `Kernel-*`, `System` or `SUnit`. Also instance variables of which one goes and another comes, as long as `renamed` doesn't say whether they are the same: `changes` has `open` true then |

`properties` names what decides, in this order: `name`, `superclass`, `kind`, `type`, `instanceVariables`, `fields`,
`equalityKey`, `constraints`, `domain`, `escapeSchema`, `exportProjection`, `classVariables`, `classInstanceVariables`,
`package`, `category`, `comment`. `newVersionPossible` is false for a refused header, a class of the kernel's packages, a
class with `subclasses`, an abstract value class with fields, a subclass of `RemoteObject`, and a class of which the image
lacks a source. `reason` is null, or says why the objects that exist can't have the variables and what to write instead.
`objects`, for other instance variables, is about how many objects the change would reach; it counts them in a short stop of the
image. `notFound` answers the header of a class that does not exist yet.

`changes` says what becomes of each instance variable, before the change and after it: `added`, `[name]`; `removed`,
`[{ name, objects }]` with how many objects have a value other than `nil` in it, `null` after the change; `renamed`, `{ old: new }`;
`moved`, whether those that stay have another order; `open`; `classes`, `[{ name, objects }]`, the class and those below it that have
objects; `users`, `[{ class, side, selector, variable, why }]`, the methods that have to come along corrected, `why` `null` for one that
uses a variable which goes, else what keeps the new name out of it; and `methods`, `[{ class, side, selector }]`, those that get a new name into their source in the same save. The browser asks by
these numbers before values go.

`code.defineClass` does one of three things:

- **A name that no class has** defines the class, of any kind, in `package`. `methods`, `[{ class, side, source, category }]`, are
  all compiled first, against the class that does not exist yet; then the class-side `initialize` runs, and the class gets
  its name last.
- **`newVersion: true`** makes a new class under the name (§28.6.2): every method of the old one is compiled anew against the
  new header, `methods` replace those of their side and selector, and the old class is retired with its instances.
- **A name that a class has, without `newVersion`,** is a change in place. It is classified first, and a `descriptorChanging`
  or `refused` header is refused with its `classification`. `package` names the class's package, or the one that the header's
  `#package` moves it to. Other instance variables (`layoutChanging`) reach every object that exists, together with `methods`, where
  `class` names a class below the changed one whose method it is. The answer has the names of the new ones, `variables`, how many
  objects changed, `objects`, `changes`, and `report`, the same as the end of a sentence about the class, in which names stand in
  backticks. `renamed`, `{ old: new }`, names the variables that only get another name, and is `{}` where none does; it has to be
  there where one goes and another comes. The methods that use such a variable get the new name by themselves.
  `removed`, `{ name: count }`, names those whose values may go, each with the number of objects that somebody was told. If more have a value, the
  change is `refused`, and if a method has to come along that isn't there, it is `compileFailed`; both have the `classification` of now,
  with its `changes`, and nothing has changed. `base`, in an entry of `methods`, is the source that whoever wrote it has seen
  ([bases](#bases-nothing-is-overwritten-unseen)). Any
  other change in place takes no `methods`. A key of a method that isn't one of the five is a `badRequest`.

`change` is `classDefined`, `classVersioned`, `classChanged` or `noChange`. `compileFailed` has the header's line and column;
for methods both are null and `text` lists each one that doesn't compile. `refused` has the property `package` for a kernel
package, the names of the subclasses that prevent a version or a removal, `BoundaryViolation` for a class-side `initialize`
that stored an object which is not shareable, and `InvalidDeclaration` for a header that the image refuses.

```text
→ { "id": 42, "op": "code.classify", "args": { "class": "Point2", "package": "Shapes",
      "definition": "Class { #name : #Point2, #superclass : #ValueObject, #kind : #value, #fields : [ #x, #y ], #category : 'Shapes' }" } }
← { "id": 42, "result": { "kind": "descriptorChanging", "properties": [ "fields", "equalityKey" ], "newVersionPossible": true, "subclasses": [],
      "reason": null, "objects": null, "changes": null,
      "text": "a descriptor-changing change of Point2 (fields, equalityKey): never applied to the existing class (§28.6.1); a new version applies it (§28.6.2)" } }
```

The warnings of a definition: a class side that overrides what the class says of itself, methods still bound to a removed
class of the name, with their number, and a method whose whole body is one block. Those of new instance variables: each
method that used a class variable or a global of the name, and means the variable now.

A package defined here has the policies of code written in the image. `code.definePackage` is refused for a name that the
registry holds, unless it says `redefine`, and for a requirement that the registry does not hold or that would close a
circle. `code.removePackage` is refused while a class is in the package or another package needs it.

### Bases: nothing is overwritten unseen

A client that lets somebody edit says what it started from. If that is no longer so, the image refuses the save with `stale`
and answers what stands there now:

| Started from | The save says | `stale` has |
|---|---|---|
| a method | `epoch`, as `code.source` answered it | `epoch`, that of the other change. A save that names it replaces that version on purpose |
| a new method | `absent: true` | `exists: true` |
| a new class | `absent: true` | `exists: true` |
| a class | `base: { definition, comment, state }`, as `code.class` answered them | `definition`, `comment` and `state` now; or `removed: true`, and the first two null |
| a method that comes with a class | `base` in its entry of `methods`, its source as `code.source` answered it | `methods`, `[{ class, side, selector, source, category }]`, those that are another one now; `source` is null for one that is gone |
| a package | `base: { requires, comment, state }`, as `code.package` answered them | `requires`, `comment` and `state` now; or `removed: true`, and the first two null |

The image compares in the manager's turn, so that a change which comes in between is found too. A new version of a class, its
removal and its definition count as a change of each of its methods. `absent` together with an `epoch`, a `base` or
`newVersion` is a `badRequest`. A save without any of them overwrites.

A change that a coding agent makes or replays is compared with the state of its target. Its `stale` has a `text` alone, which
names the class, the method or the package, with its state then and now.

### Under a project

Under `--project` every change that would alter what the kernel defines is `refused` with the reason `kernel`, before any effect:

- a method of the kernel saved over, under any protocol, or removed, or a protocol removed that holds one;
- a method filed into a package of the kernel;
- a class of a kernel package defined, moved, changed, made anew or removed; a kernel package redefined or removed;
- a class named like a global that the image has;
- an extension that a superclass of the kernel understands already, for it would override it.

A new method for a class of the kernel is filed under an extension category of a package of the application, `*Shapes`, and
goes into that package's `<Class>.extension.st`.

With and without a project, a method is `refused` in a category whose star names no package, whether it is saved or comes with its
class: it would get into no file. So is a new package that would take methods from another, as the longest name that a category
can mean, and the removal of one that has methods on other packages' classes: each would leave a method in a file where the next build refuses
it, or doesn't look. The refusals name the methods, and for a new package the category to save each in first. A program or an evaluation
is not refused such a package: the sources' writer moves the methods to the new package's files as soon as that one gets its `package.st`.

## Files on disk

With a sources root the image knows when a file changes outside it
([how](web-server-and-sessions.md#files-that-change-outside-the-image)). Changes come as [events](#the-changes) of the writer
`disk`, with the kinds `methodOnDisk`, `classOnDisk` and `packageOnDisk`. Until they are taken in, a change of the class or
package is refused: `{ "tag": "conflict", "text": …, "files": [ "Shapes/Square.class.st" ] }`.

`code.diskChanges { paths? }` answers `{ files: [{ path, hash, targets }], readOnly }`, `hash` being the file's SHA-256 now,
or null for a file that is gone. Each target:

| Field | Meaning |
|---|---|
| `key`, `kind` | `Square >> area`, `Square class >> new`, `class Square` or `package Shapes`; `method`, `class`, `package`, or `file` for one that can't be read as Tonel |
| `class`, `side`, `selector` | its address |
| `state` | `disk`: the image still has the version that the file had. `both`: the image changed it too |
| `disk`, `image`, `base` | the three versions, the base being what the image last read or wrote. `category` is the one on disk |

`code.loadFromDisk { files: [{ path, hash, keep? }], renamed?, removed?, check? }` takes the files' versions into the image, if they still are what
`hash` says: first the packages' records, then classes defined or changed, methods saved, methods removed, classes removed.
A method whose category doesn't name the package in whose directory its file is stays out, with the builder's sentence.
`keep` has the keys of targets changed on both sides of which the image's version stays and is written over the file.

If a class header among them takes values from objects that exist, or has a new instance variable where another is missing, somebody
has to say what they want: `renamed`, `{ class: { old: new } }`, and `removed`, `{ class: { name: count } }`, mean what they do for
`code.defineClass`. As long as something is open, nothing of any file is taken in, and the answer is `refused` with `questions`,
`[{ path, class, text, changes }]`: `changes` as in `code.classify`, its `users` only those that no file corrects, or null where the
request itself is at fault, and `text` with what to send. If a variable's new name has to come into a method whose file differs on
disk and isn't among `files`, it is a `conflict` that names it in `files`, and nothing is taken in either. `check: true` takes nothing in either, and answers
`{ plans: [{ path, class, text, taken, removed }], refused: [{ path, target, text }], open: [{ path, target }], moved: [{ path, target }] }`: in `plans` what would become of the objects, or why the
header would be left out, and in `removed`, `[{ name, objects }]`, how many have a value in what goes; in `refused` the other targets that would
not be taken in; and in `open` those of which that shows only then: a method beside a class or a package that comes in too, which may not compile, and
a class that is new. `moved` has those that are gone from their file and stay in the image: another file has them now.

It answers `{ files: [{ path, state }], refused: [{ path, target, text }], remaining: [{ path, targets }], written, warnings, reports }`, where
`reports`, `[{ class, text }]`, says what has happened to the objects, and `written` has the files of the methods that got a
variable's new name by themselves beside those of `keep`:

| `state` | Meaning |
|---|---|
| `adopted` | taken in |
| `remaining` | something of it was refused, and the file still differs |
| `changedAgain` | the file is no longer what `hash` says. Nothing of it was taken |
| `inSync` | it doesn't differ, or the image has caught up with it |
| `returned` | somebody put the file back as it was |

Without a sources root both are `unavailable`. On a server that serves read-only, `keep` is refused with `readOnly`, for it
would write.

## The changes

Two subscriptions tell of changes to the code, whoever makes them. `changes.subscribe` is the full one. `code.subscribe {}`
and `code.unsubscribe {}`, for a simple client, switch the event `code.changed { kind, class, side, selector, epoch }` on and
off. In both, a `classChanged` has `properties` too, the properties of the header that changed; with `instanceVariables` among
them the objects of the class have other variables now.

| Operation | Answers |
|---|---|
| `changes.subscribe { since?, life? }` | `{ seq, life }`: the number of the last change, and the run of the image to which the numbers belong; each run goes on from the saved image's number. With `since` the changes after it are sent first, as far as the image still has them, the last 1,024. A `since` with another `life` sends all it has, after a gap |
| `changes.unsubscribe {}` | true |
| `changes.list { limit? }` | `{ seq, changes }`, the latest first; 200 if `limit` is missing, 1,024 at most |
| `changes.versions { seq }` | that change with `source` and `previous`, the sources of the method that it installed and of the one before, null where there is none |
| `changes.watch { view, items }` | `{ view, seq, count }`, [below](#views-that-watch) |
| `changes.marks {}` | what the agents' workspaces depend on, [below](#views-that-watch) |

The event `changes.changed`:

| Field | Meaning |
|---|---|
| `kind` | `methodAdded`, `methodChanged`, `methodRemoved`; `classDefined`, `classDeclared`, `classChanged`, `classVersioned`, `classRemoved`; `packageDefined`, `packageChanged`, `packageRemoved`; `globalBound`; and the three of the [files on disk](#files-on-disk) |
| `class`, `side`, `selector` | what was changed. `class` is the package's name for a package. `side` and `selector` are null but for a method |
| `epoch` | the code-modification epoch after it |
| `seq` | its number |
| `package` | the package that it concerns; for an extension, the extending one |
| `origin` | who made it: `browser session 3`, `workspace w…`, `evaluation in browser session 3`, `recovery`, `disk`, or null if nobody said |
| `workspace` | the handle of the agent's workspace, or null |
| `time` | when, in milliseconds of the wall clock |
| `returned?`, `unread?` | true for a file that is back as it was, and for one that can't be read |
| `view?`, `aspect?` | only for a view that watches |

`changes.gap { lost }` says that changes are missing: the client was too slow, its `since` was too old or of another run, or
something changed code without saying so, which the image notices within a second. A client reads again what it shows.

### Views that watch

A view of a client says what it shows, and hears of these things alone:

```text
→ { "id": 18, "op": "changes.watch", "args": { "view": "browser", "items": [ { "kind": "packages" },
      { "kind": "classes", "package": "Shapes" }, { "kind": "method", "class": "Point2", "side": "instance", "selector": "x" } ] } }
← { "id": 18, "result": { "view": "browser", "seq": 312, "count": 3 } }
← { "event": "changes.changed", "data": { "view": "browser", "aspect": { "kind": "method", "class": "Point2", "side": "instance", "selector": "x", "package": null },
      "kind": "methodChanged", "class": "Point2", "side": "instance", "selector": "x", "epoch": 1250, "seq": 313, "package": "Shapes",
      "origin": "workspace w3f1c09a2b4d5e6f7", "workspace": "w3f1c09a2b4d5e6f7", "time": 1798763882718 } }
```

- `view` is a name of 1 to 40 letters, digits, `-` and `_`. Each call replaces the view's items.
- The items by kind: `method` with class, side and selector; `protocols` with class and side; `definition`, `comment`,
  `references` and `class` with class; `implementors` and `senders` with selector; `classes`, `packageRecord` and `package`
  with package; and `packages`.
- A client watches first and reads after. `seq` was taken before its reads, so no change falls between.
- A view hears each change once, and none that the same session made.
- `changes.gap { view, lost, dropped? }` says that the view's queue of 256 was full, or that the image dropped registrations.
  The view registers and reads again.

`changes.marks {}` answers `{ workspaces, packages, classes, methods, wholeClasses, wholePackages }`: the agents' workspaces,
and, by name, which of them depend on what. A method's key is `Point2 instance x`. `wholeClasses` and `wholePackages` have
the workspaces that depend on all of a class or a package.

## The approvals

When an agent would replace what another writer made, the MCP endpoint asks the user, and every tab may answer
([how](web-tools-and-mcp.md#notices-the-gate-and-the-users-approval)).

| Operation | Answers |
|---|---|
| `approvals.subscribe {}`, `approvals.list {}` | `{ approvals, grants }`: the questions that are open and the grants in force. The first also switches the events on, until the connection ends |
| `approvals.unsubscribe {}` | true |
| `approvals.answer { approval, decision }` | the same two, once the answer was taken. `decision` is one of the approval's words |
| `approvals.revoke { grant }` | `{ grant }`, once it was taken |

An approval is `{ approval, kind, workspace, session, tool, message, choices, askedAt, expiresAt, state, decision?,
answeredBy? }`: its number; `write`, or `accept` for files that differ; who asks, and with which tool; the text for the user
with the difference, in which the time of the other change is told from `askedAt` backwards, *4 minutes ago*; `choices: {
yes, no, yesMeans, noMeans, grant?, grantMeans? }`, the words to answer with and what they mean; the times in milliseconds of
the wall clock; `pending` or `answered`.

A grant is `{ grant, client, session, by, at, approval, writer }`: its number, the agent's session and the workspace's
number, who gave it (`the dialog`, `browser session 3`) and when, the approval with which it came, and the writer who need
not ask any more.

The event `approval` has a `kind`:

| `kind` | More fields |
|---|---|
| `asked` | `approval`, the whole record |
| `answered` | `approval`, its number; `decision`, `yes`, `no` or `grant`; `session`, the tab that answered |
| `settled` | `approval`; `how`: `applied`, `declined`, `expired`, `withdrawn`, `closed` or `dropped` |
| `granted` | `grant`, the whole record |
| `grantEnded` | `grant`, its number; `how`: `revoked`, `ended` or `closed` |
| `gap` | `lost` |

Only the session of a live tab may answer or revoke; any other is `refused`. An answer is also `notFound` if the question is
no longer open, `answered` if another tab was faster, and `unavailable` if no endpoint takes it.

## The activity

`activity.subscribe {}` answers true. The server then tells what happens in its sessions, with the event
`activity { kind, session, role, name, time }`: `sessionOpened`, `sessionClosed`, `workspaceOpened`, `workspaceClosed`, and
`evaluationStarted`, `evaluationEnded`, `evaluationCancelled` for an evaluation or a test run. `{ kind: "gap", lost }` says
how many are missing. The subscription begins with the listener's next turn, so what happens before that isn't heard.
`activity.unsubscribe {}` ends it.

## Objects

A session keeps the objects with state that its evaluations answered, and those that were reached through them, each under a
**handle**: a number that counts up from 1 and is never used for another object. It keeps 64. Beyond that, the one that was
handed out longest ago goes; an object handed out again keeps its handle and counts as new. A kept object stays alive until
it is released, dropped, or the session ends.

| Operation | Answers |
|---|---|
| `inspect.object { ref }` | `{ ref, className, printString, kind, identityHash, hash, isValue, retired, descriptor? }` |
| `inspect.fields { ref }` | `[{ name, className, printString, readable, ref? }]`, the named instance variables in the order of their slots. Of a block that an evaluation answered: the variables that it uses of the scopes around it, by name, with what they held then, its `receiver` if it uses one, and its `method`; of any other block the names with `readable: false`, and `method`. Of a context: `method` |
| `inspect.elements { ref, from?, limit? }` | `{ ref, size, from, limit, elements: [{ index, name, className, printString, readable, ref? }] }`, the indexed elements from `from`; `size` is 0 for an object without any; 64 if `limit` is missing, 256 at most |
| `inspect.id { ref }` | `{ id }`, the numeric object ID. Asking for it reserves it for good (§2.5), so it is never in another answer |
| `inspect.release { ref }` | true. The object is kept no longer |
| `diag.owner { ref }` | `{ domain, pid, actor, referenceFree }`, to whom it belongs |

```text
→ { "id": 31, "op": "inspect.object", "args": { "ref": 3 } }
← { "id": 31, "result": { "ref": 3, "className": "Fraction", "printString": "(3/4)", "kind": "value", "identityHash": 3462587142, "hash": 3462587142,
      "isValue": true, "retired": false, "descriptor": { "version": 1, "fields": [ "numerator", "denominator" ],
                                                         "equalityKey": [ "numerator", "denominator" ], "domain": "numeric" } } }
```

- `kind` is `identity`, `value`, `class`, or `protocol` for an object that is reached through its protocol alone: a future, a
  process, a shared reference, an actor's reference, a shared region, compiled code, a descriptor and the like. Such an
  object has no fields and no elements.
- `printString` is cut at 1,000 characters and then ends with `...`. An error while printing stands there in angle brackets.
- `hash` is null if computing it fails. `retired` says whether the class's name no longer finds it. `domain` in the
  descriptor is a name, or for a nominal domain its number, which tells two versions of a class apart.
- `ref` of a field or an element is there if its value has state. `readable` is false, and `printString` null, for one that
  the session may not read.
- `domain` of an owner is `process` with its `pid`, `actor` with its reference hash, `shared`, `image`, `value`, `runtime`,
  `readOnly`, `escrow`, `discarded` or `retired`. What an evaluation allocated belongs to the session's evaluator, an actor.
- A stand-in of a remote object is a `protocol` object that lists `oid` and `timeline` as its fields. Its home is not asked.

**Errors.** `notReadable { reason, className }` with the reason `OwnershipError`, or `AccessSuspended` while the object is
lent (§28.2: reflection passes by no rule of ownership); `diag.owner` answers all the same, for it reads no contents.
`notFound` for a handle that names nothing. `refused` by `inspect.id`, with the reason `MessageNotUnderstood`, for a value,
which has no ID (§2.1), and for a stand-in.

An evaluation whose value the session may not print fails as `evaluationFailed`; such an object is reached as a field of
another. The session decides what is readable by one read of one slot, the first named instance variable or else the first
element, and never follows it. An object that protects its slots counts as not readable only if it can't print itself either.

## Actors and regions of the session

`lifecycle.self {}` answers `{ name, priority }` of the session's own process, and nothing of another one (§8.11.7). `name`
is null if it has none.

`lifecycle.actors {}` answers `{ kept, limit, actors: [{ ref, name, role, state, turn, control, closable, reason }] }`: the
session's evaluator, the listener, the sources writer if there is one, and the actors that its evaluations answered, the
newest first, 16 at most.

- `role` is `evaluator`, `listener`, `sourcesWriter` or `kept`. Only a `kept` one has a `ref`.
- `state` is `accepting`, `closing` or `terminated`. `turn` is the process of the turn that runs now, a fresh one for each
  turn, or null.
- `control` says whether the session holds the actor's control, `closable` whether `lifecycle.closeActor` would close it now,
  and `reason` why not.

`lifecycle.closeActor { ref }` closes it: new messages are refused, those that wait never start, and the turn that runs is
asked to stop (§15.7). It answers `{ ref, state }`, `terminated` for an idle actor and `closing` while a turn settles. Only
the process that spawned an actor, or the actor itself, may close it. Each evaluation runs in a process of its own, so an
actor that an earlier evaluation spawned is `refused` with `OwnershipError`. `ActorUnavailable` is the reason for one that is
closing or has ended.

`lifecycle.regions {}` answers `{ kept, limit, regions }`: the owned and the shared regions that the session's evaluations
answered, the newest first, 16 at most. The image's own region, 0, is never among them.

```text
← { "id": 17, "result": { "kept": 2, "limit": 16, "regions": [
      { "id": null, "kind": "shared", "sealed": false, "managed": false, "registrations": null, "grants": null },
      { "id": 23, "kind": "owned", "sealed": false, "owner": true, "grants": [], "registrations": [
          { "kind": "subregion", "valid": true, "first": null, "length": null, "target": null, "parts": null },
          { "kind": "range", "valid": true, "first": 1, "length": 4, "target": "Array", "parts": null } ] } ] } }
```

- An **owned** region has `owner`, false once it belongs to somebody else. A **shared** one has `managed`, whether the
  session made it. Where either is false, `registrations` and `grants` are null, and for a shared region `id` too: that is
  what any holder may know.
- `sealed` says whether a transfer unit holds the region. It is always false for a shared one.
- `registrations` are the footprints registered in it: `subregion`, `range` with `first`, `length` and the class of its
  `target`, or `union` with its number of `parts`.
- `grants` are what is lent from it now: `[{ mode, footprintKind, holderPid, state }]`, with `exclusive` or `readOnly`, the
  footprint's kind, or `region` or `sharedStorage`, and `active` or `returning`.

This is the ordinary state (§4.16.7): it does not claim that an access is possible now, and it shows nothing of a transaction
in progress. A loan that the session's own evaluation makes can't be seen here, for the operation waits for that evaluation.
`diag.grants` shows it, to another session.

## Diagnostics

`diag.attempts`, `diag.actors`, `diag.waitChains` and `diag.grants` take `limit?`, 50 if missing and 1,000 at most, for each
kind of record. Their totals count all.

### Processes and workers

`diag.processes {}` answers `{ processes, ledger }`. The asking session's own process comes first. `ledger` has ten counts:
`children`, `childrenCapacity`, `endpoints`, `endpointsCapacity`, `pendingEndpoints`, `readyEndpoints`, `abandonedEndpoints`,
`discardedUnits`, `regions`, `sharedStorages`.

```text
{ "pid": 7, "name": "session 1", "band": 1, "pool": "default", "state": "running", "waitKind": null, "steps": 4120, "inTransaction": false,
  "workers": 1, "workerParts": { "running": 1, "attempts": 0, "members": 0 }, "localWords": null, "localFreezes": null }
```

| Field | Meaning |
|---|---|
| `pool` | `default` or `secondary` |
| `state` | `runnable`, `running`, `waiting` or `terminal`. An ended process has a row only if it is the host's, which may still read its outcome; the scheduler forgets a child that has settled |
| `waitKind` | why it waits: `service` for a socket or a file, `future`, `scope`, `checkpoint`, `sleep`, `access` for a shared storage, `turn`, …; or null |
| `inTransaction` | whether it is in an attempt or at its retry point |
| `workers`, `workerParts` | how many workers are active for it: the one that runs it, those that run its speculative attempts, and those that run the members of its structured operations, at any depth |
| `localWords`, `localFreezes` | under `--low-latency` the words of its local domain and how often it was frozen; otherwise null |

A process that another worker runs is listed with its name and steps, for the snapshot is taken while the world stands still
for a moment. Now and then both are missing: while a worker takes the process up or waits to stop the others, and as long as
the process waits in the operating system.

`diag.workers {}` answers `{ executor, total, busy, attempts, spinning, sleeping, pools: [{ pool, workers, busy, attempts,
spinning, sleeping }] }`: `reference` or `parallel`, the worker threads, those that run something, those of them that run a
speculative attempt, and the idle ones that look for work or are asleep. Counts only: never which worker runs what.

### Transactions and Level 0

`diag.attempts { limit? }` answers the transactions in progress, the oldest first, of one snapshot of 1,024 at most, which
leaves out a process that another worker runs at that moment. The reply is `{ total, byState, retries, families, members,
byMember, level0, level0ByState, attempts }`:

```text
{ "pid": 84, "name": "member 1 2", "retries": 0, "state": "parked", "waitKind": "turn", "reads": 0, "redo": 0, "undo": 0, "grants": 1, "layers": 0,
  "parent": 82, "position": 1, "mode": "head", "member": "complete", "outcome": "succeeded", "reexecutions": 0, "family": null, "depth": 1 }
```

| Field | Meaning |
|---|---|
| `retries` | how many attempts the transaction has discarded |
| `state` | `running`; `parked` on a wait of the kind `waitKind`; `committing`; `retrying`, at its retry point between two attempts, with `access` if it waits for a loan to return |
| `reads`, `redo`, `undo` | the sizes of its read set, its redo buffer and its undo log |
| `grants`, `layers` | the transaction-local grants that it holds, and its open `atomicNested:` layers |
| `parent`, `position`, `mode`, `member`, `outcome`, `reexecutions` | of a member of a family of closed children: the process of the attempt that admitted it; its position, from 0; `head` or `candidate`; `running`, `complete`, `awaitingTurn`, `reexecuting` or `abandoning`; its outcome, `succeeded`, `failed`, `cancelled` or `exhausted`, provisional until the family's owner establishes it. All null otherwise |
| `family` | of the attempt that admitted a family: `{ owner, positions, frontier, succeeded, failed, cancelled, invalidations, reexecutions, window, unstarted, doomed, members }`. `frontier` is how many positions are established, in logical order, `invalidations` the contributions that were discarded as invalid, `window` how far members may run ahead, `unstarted` the positions not begun, `doomed` whether the transaction can no longer commit, `members` the pids of those listed |
| `depth` | its level in the tree. The records come as a tree: each followed by its family's members, in the order of their positions |

Under `--level0` and `--level0=broad` the speculative attempts are listed as well, with `kind` `level0`, `class`, `selector`
and `slot`, and the state `issued`, `running`, `done` or `dropped`. `level0` counts them and `level0ByState` their states;
the other tallies count the transactions alone. Under `broad` the slots of a chain are listed so, and the chain itself shows
in the counts. The asking process's own attempts are resolved before the snapshot.

`diag.levelZero {}` answers the mode, `disabled`, `restricted` or `broad`, and the session's counts, all 0 without the option:

- `candidates`, the sends considered; `attempts`, `accepted`, `dropped` with its causes `droppedByGuard`,
  `droppedByException`, `droppedByEpoch`, `droppedByCancellation`, `droppedByPressure`; `helped` and `waited`, the
  observations that ran an attempt themselves or waited for one; `rewinds`, `suppressed`, `liveAttempts`;
- of the chains: `segments`, `released`, `recovered` with its causes `recoveredByInterference`, `recoveredByDrop`,
  `recoveredByEpoch`, `recoveredByAuthority`, `recoveredByCancellation`, `recoveredByExhaustion`; `storesLogged`,
  `sharedReads`, `sharedWrites`, `writesReleased`; `resolvedByStepBound`, `resolvedAtPickEnd`.

### Actors and what waits for what

`diag.actors { limit? }` answers `{ total, terminated, reclaimed, capacity, actors }`, the actors that have not ended first:
`{ name, state, activeTurn, queued, capacity, pendingSenders, turns, failures, referenceHash }`. An actor's `capacity` is
null for an unbounded mailbox. `reclaimed` counts the records that are gone because nobody refers to the actor any more, and
the outer `capacity` is how many actors may exist at once.

`diag.waitChains { limit? }` answers `{ total, cycles, chains: [{ cycle, edges }] }`, the cycles first. A cycle is a deadlock
that the runtime names and does not resolve (§15.9.1). An edge:

```text
{ "pid": 2327, "actor": "A", "waitKind": "future", "request": "active", "target": "B", "targetPid": 2328, "known": true }
```

`actor` is the one whose turn the process runs, or null. `request` is `queued` or `active` for a request to an actor,
`pending` for a sender that waits for room. `target` is the actor and `targetPid` the process on which it depends. `known` is
false for what the runtime can't follow, a service, a sleep or a checkpoint, and such an edge ends its chain. An access that
waits has neither actor nor target; its `targetPid` holds the loan that suspends it, or is the access queued ahead. A holder
that waits itself is preferred, so that a cycle shows. A transaction at its retry point always depends on a holder.

### Loans and structured operations

`diag.grants { limit? }` answers `{ leases, scopes, ledger }` for the whole image:

- `leases`: `{ total, byKind, byClass, byState, byCoverage, byDepth, maxDepth, records }`, the active ones first. A record is
  `{ kind, class, state, holderPid, holderName, depth, coverage, transaction, regionKind, regionId }`: `exclusive`,
  `readOnly` or `allocation`; `ordinary` or `transactionLocal`, this one with the age of its `transaction`; who holds it; its
  depth in the tree of leases; `subtree`, `range`, `union`, `fresh` or `sharedStorage`; and the region's kind (`process`,
  `actor`, `shared`, `image`, `escrow`, `discarded`, `runtime`, `retired`) and its id, the one of `lifecycle.regions`, both
  null for a shared storage. The default allocation lease of a structured child has no record. `maxDepth` is null without a
  lease, and `holderName` for a process that has no row yet;
- `scopes`: `{ total, byKind, byState, unsettled, records }` with `{ kind, state, ownerPid, ownerName, positions, unsettled,
  cancelled }`: `scope`, `collect`, `do`, `collectTransfer`, `fold`, `fixedTree` or `associative`; `open`, `settling`,
  `settled` or `exited`;
- `ledger`: `regions`, `leases`, `leasesCapacity`, `scopes`, `aggregatesCapacity`, `temporaryFootprints`, `offerChannels`,
  `offers`.

### Collections

`diag.collections {}` answers the collector's counts: `count`, `totalMillis`, `maxMillis`, `lastLiveWords`,
`lastRootsVisited`; by what asked for them `byThreshold`, `byRequest`, `byIdle`, `bySave`, `byBackstop`, `byLocalSpaceFull`,
`byLayoutChange`; and by their pause `pausesBelow1Ms`, `pauses1To10Ms`, `pauses10To50Ms`, `pauses50To100Ms`,
`pausesFrom100Ms`. Each of the two sets sums to `count`.

## The system

`diag.system {}` answers in one reply all that the System view shows. Words have `wordBytes` bytes, 8.

| Field | What it holds |
|---|---|
| `options` | what the session runs with: `executor`, `workers`, `pools`, `secondaryPool` (null without one), `seed`, `levelZero`, `speculationWindow`, `ledgerCapacities` `{ children, endpoints, actors, leases, aggregates }`, `mailboxCapacity`, `ceilingWords` (null with a fixed heap), `fixedWords` (null without one), `copyThreads` and `breakEvenWords` in force (0 once the threads were set at run time), `knee` and `countedUp` as the start chose them, `placement`, `compaction`, and `methodCache` `{ sets, fixed, methods }` |
| `heap` | `liveWords` after the last collection, `thresholdWords`, `carvedWords`, `touchedWords`, `sideTableWords`, `switched`; `collections`, `lastMillis`, `maxMillis`, `totalMillis`, `elapsedMillis`, `pauseShare`; `compactions`, `compactionLastMillis`, `compactionMaxMillis`, `switches`; `lowSpace` (`normal`, `low`, `critical`), `lowSpaceEpisodes`, `lowSpaceCriticals`, `lowestRoomWords` |
| `collections` | the record of `diag.collections` |
| `triggers` | the collections by what asked for them: `threshold`, `requested`, `idle`, `save`, `backstop`, `localSpaceFull`, `layoutChange` |
| `pauses` | the collections by their pause: `below1Ms`, `from1To10Ms`, `from10To50Ms`, `from50To100Ms`, `from100Ms`, and `hiccups`, the last two together |
| `compactions` | `compactions`, `lastMillis`, `maxMillis`, `lastLiveWords`, `lastMovedWords`, `densePrefixWords`, `lastThreads`, `setting`, `switches`, `sideTableWords` |
| `copyThreads` | `knee`, `breakEvenWords`, `placement`, `countUpMicros`, `ended`, `steps` `[{ threads, words, nanos }]`, `lastThreads`, `lastPlanned`, `observed`, `lastSlowdownPermille`, `mismatch`, `refusedClaims` |
| `idleTrigger` | `on`, `collections`, `waits`, `backstops`, `backstopWaits`, the gaps declined as `unworthy`, `unfit` and `pendingTurns`, `deferred`, and `lastPredictedMicros`, `lastMicros`, `longestPredictedMicros`, `longestMicros` |
| `localSpace` | `{ on: false }` without `--low-latency`; with it [below](#the-young-space) |
| `transactions` | `commits`, `retries`, of them `conflicts` and `waits`, `aborts`, `abortsByException`, `abortsByCancellation`, `abortsByExhaustion` |
| `jit` | `setting`, `entries`, `compiled`, `compiledBytes`, `usedBytes`, `budgetBytes`, `limitBytes`, `flushes`, `grows`, `full`, and `exits` `[{ cause, count }]`, null unless `MANYTALK_JIT_STATS` is set |
| `ledger` | the ten counts of `diag.processes` and `leases`, `leasesCapacity`, `scopes`, `aggregatesCapacity`, `temporaryFootprints`, `offerChannels`, `offers` |
| `actors`, `weakReferences` | `{ existing, reclaimed, capacity }`; `{ cleared, ephemeronsCleared, symbolsDropped, actorsCollected }` |
| `levelZero` | the record of `diag.levelZero`, or null without a Level 0 option |
| `tunables` | what `system.set` changes: `[{ name, option, kind, value, min?, max?, choices?, settable, reason }]` |

**What they count:**

- **Triggers.** `threshold`: an allocation found the space full. `requested`: somebody asked, the tools, a test run or a
  stress option. `idle`: nothing else ran. `save`: an image was being saved. `backstop`: the idle trigger gave memory back by
  a compaction. `localSpaceFull`: the young space had no room left. `layoutChange`: a class got new variables, and so
  did its objects.
- **The idle trigger.** `collections` and `waits`: those that it made, and those for which a process had to wait. `backstops`
  and `backstopWaits`: the same of its compactions. It declines a quiet gap that is not worth a collection (`unworthy`), one
  for which it predicts too long a pause (`unfit`), or while an actor's turn is pending (`pendingTurns`); `deferred` counts
  the decisions that a timer put off.
- **Copy threads.** `knee` is the number that the start found best, in `countUpMicros`, and `steps` how it got there.
  `lastThreads` copied in the last collection, `lastPlanned` were offered. `observed` counts the later collections of more
  than 64 MiB that were compared with that start, `lastSlowdownPermille` is the last one's time for a word against it, and
  `mismatch` says that 4 of the last 8 took more than 2.5 times as long. `refusedClaims` counts jobs that ran without helpers
  because another heap had them.
- **Transactions**, counted where an attempt ends: a retry is a conflict, or a wait for a loan or for a pending state; an
  abort comes from an exception that left the transaction, a cancellation, or a record of its reads that could not grow.
- **The JIT.** `entries` of the code table, one for a method in a mode, compiled, refused or waiting, and how many of them
  are `compiled`; `usedBytes` of the region against its size now, `budgetBytes`, and its limit; `full` while it waits for its
  code to pay back.

What it all means for the collector stands in [part 5](heap-and-collector.md).

`system.collectGarbage { compacting? }` collects now and answers `{ compacting, compacted, collections, pauseMillis, before,
after }`, the last two with `liveWords`, `carvedWords`, `touchedWords`, `thresholdWords` and `sideTableWords`. With
`compacting` true it compacts in place and gives memory back; under `--gc-compact never` it copies, and `compacted` is false.

`system.set { name, value }` changes a setting while the image runs and answers `{ name, value, previous }`. It holds from
the next collection on, never inside one.

| `name` | `value` | `refused`, with the reason `InvalidArgument` |
|---|---|---|
| `copyThreads` | 1 to 4,096 | more than the processors that the process may use, less one, unless it is the start's number; and under the reference executor with a Level 0 option, where a seed has to repeat |
| `compaction` | `auto`, `always`, `never` | `never` while the heap is switched, with a ceiling below twice the live words, with the threshold past half the ceiling, or with pages that a compaction touched |

After either, `auto` decides again whether the heap is switched.

### The young space

Under `--low-latency`, `localSpace` is `{ on, inForce, words, freezes, collections, escapes, now, stops, topRows, checks }`:

| Field | What it holds |
|---|---|
| `inForce` | `budgetWords`, `liveBoundWords`, `footprintBoundWords`, `sizeCutWords` |
| `words` | `localWords`, `localObjects`, `globalWords`, `localShare`, and `global`, the words that went to the common heap by reason: `attempt`, `execution`, `tag`, `detached`, `blocked`, `format`, `class`, `size`, `full` |
| `freezes` | by cause: `footprint`, `bound`, `attempt`, `primitive`, `native`, `overflow`, `reflection`; and `frozenWords` |
| `collections` | `count`, `totalMillis`, `longestMillis`, `overOneMs`, `markedWords`, `framesRead` |
| `escapes` | `walks`, `escapedObjects`, `escapedWords`, `largestWalk`, `crossings` |
| `now` | `domains`, `carvedWords`, `frozenPendingWords`, `poolWords` |
| `stops` | `stops`, `chunkWords`, `copiedWords`, `spaceFull` |
| `topRows`, `checks` | `[{ row, freezes }]`, the primitives that froze the most; `foreign` and `violations`, 0 unless the checks run |

The live bound is four budgets. The reasons why words went to the common heap: an attempt's (`attempt`), the execution's own
(`execution`), another tag (`tag`), no domain (`detached`), a primitive running that freezes (`blocked`), a weak format
(`format`), a class that stays global (`class`), past the size cut (`size`), the space full (`full`). Freezes by `footprint`
mean that fragmentation used up the budget; by `primitive`, that a primitive ran that is not known to be safe, and `topRows`
names those: five at most. `crossings` are escapes at the runtime's own borders, `frozenPendingWords` wait for the next
global stop, and `copiedWords` were alive when a stop took the space. [The process-local young
space](heap-and-collector.md#the-process-local-young-space) explains the words.

## The server

| Operation | Answers |
|---|---|
| `server.evaluations {}` | `{ evaluations: [{ pid, session, evaluator, own }] }`: the turn that each session's evaluator runs now, an evaluation or for a moment another request. `own` is true for the asking session's |
| `server.cancelEvaluation { pid }` | true, once the cancel was handed to the session whose evaluation runs in the process: this one, another tab's, or an agent's workspace |
| `server.cancelConnection { pid }` | true, once the process that serves another tab was asked to end. Its session ends with its evaluation, the socket closes with the status 1000, and the client connects to a new session |
| `server.workspaces {}` | `{ workspaces: [{ workspace, session }] }`: the agents' workspaces of this run, open and closed, the last 256, by the handle that a change's `origin` and `workspace` name and the session's number. A client calls a workspace by its number, as the MCP endpoint does in the text of an approval |
| `server.stop {}` | true, or an array of sentences for what was saved and could not be written into the files, with one more try. Then the listener stops, every connection closes, and the command exits with 0 |

`server.cancelConnection` of the own process is `ownConnection`. A process that serves no tab, or runs no evaluation, is
`notFound`. These are controls of the server over its own tasks. They read nothing of the process that they end (§28.2).

## Where it is implemented

`ToolSession` reads a request in `handleText:` and finds its operation in `dispatch:args:id:`. `evaluatorOperations` lists
the nine that go to the evaluator. Its class comment describes each operation once more, by its method. `web/app.js` is the
page's client: `MtClient` matches replies, keeps the session's id, connects again with a growing pause of 0.5 to 10 s, and
hands events to whoever listens. Some habits of the page that another client may want: it registers what it shows before it
reads it; it applies more than 16 waiting notices as one reading afresh; it reads the marks of what agents depend on every 5
seconds while the Browser is shown; it asks `code.findClass` once typing has paused for 120 ms. An image that starts again
counts its epochs from 0, so after a reconnection the page compares the text that it started from, and then takes that text's
epoch anew. The page lives at `127.0.0.1` and opens a new address there alone. After a new start of the server the old token
opens nothing, and a browser does not tell its page why a connection was not opened: the page asks for `/web/style.css`,
which needs no token, and if that is answered twice and no connection opened, it asks for itself with its token. At `403` it
stops trying and says so ([the tokens](web-server-and-sessions.md#tokens-and-origins)). There is one `<mt-transcript>`, which
the menu moves into the view that shows it. Each tool is a custom element in a file of its own:

| Tool | Element, file | Operations |
|---|---|---|
| Browser | `<mt-browser>`, `web/mt-browser.js` | `code.*`, `changes.watch`, `changes.marks`, and `eval.evaluate` from the editor |
| Changes | `<mt-changes>`, `web/mt-changes.js` | `changes.subscribe`, `changes.list`, `changes.versions`, `server.workspaces` |
| Approvals | `<mt-approvals>`, `web/mt-approvals.js` | `approvals.*` |
| Workspace | `<mt-workspace>`, `web/mt-workspace.js` | `eval.evaluate`, `eval.choose` |
| Transcript | `<mt-transcript>`, `web/mt-transcript.js` | `transcript.*` |
| Processes | `<mt-processes>`, `web/mt-processes.js` | `lifecycle.self`, `lifecycle.actors`, `lifecycle.closeActor`, `diag.processes`, `diag.workers`, `diag.attempts`, `diag.levelZero`, `diag.actors`, `diag.waitChains`, `diag.collections`, `server.*`, `activity.*` |
| Regions | `<mt-regions>`, `web/mt-regions.js` | `lifecycle.self`, `lifecycle.regions`, `diag.grants` |
| Inspector | `<mt-inspector>`, `web/mt-inspector.js` | `inspect.*`, `diag.owner` |
| System | `<mt-system>`, `web/mt-system.js` | `diag.system`, `system.collectGarbage`, `system.set` |
| The menu, the connection's state, the notices | `web/app.js` | `session.*`, `eval.choose`, `eval.completed`, `eval.waiting`, `system.lowSpace` |

**What the page keeps.** In the tab's `sessionStorage`, so that a reload comes back to it: the token
(`manytalk.sessionToken`) and the session's id (`manytalk.session`), the tab shown (`manytalk.view`), the workspace's text
and selection (`manytalk.workspace`), whether it shows a wait (`manytalk.waiting`), the browser's selection
(`manytalk.browser`), its empty protocols (`.protocols`), its unsaved text with the base (`.unsaved`, `.unsavedPackage`) and
the text that *Take theirs* put aside (`.undo`), the inspector's handle and trail (`manytalk.inspector`), the last change
seen (`manytalk.changes`) and the System view's settings (`manytalk.system`). In `localStorage` only `manytalk.worked`, a
yes, by which the browser leaves out its line for beginners. Chrome's *Duplicate tab* copies the `sessionStorage`, which is
how two tabs come to present one id.
