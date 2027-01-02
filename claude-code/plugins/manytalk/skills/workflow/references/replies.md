# What the tools answer

Read this when a reply's shape matters: which field to take, what an error tag means. Each tool
answers a text for the model and the same as structured content; the examples below are the texts
of a real session over a small project, `Shapes` (a value class `Square`, a test package), with
the paths shortened. Every argument is in [tools.md](tools.md).

## Errors

A tool that fails answers an error whose text begins with its tag:

| Tag | Meaning |
|---|---|
| `evaluationFailed` | The evaluation signalled an error, or did not compile (`CompilationError: …`); the text, then the logical stack, innermost frame first, the ten innermost with the line of the source and the expression in it between « and ». `CodeChangeConflict: …` names a method, a class or a global another writer changed last — or the image's own code, as the build loaded it (D143) —, which an evaluation — or an actor or a future it started — does not replace |
| `evaluationWaiting` | Not run: an evaluation of the workspace waits at its error; `waiting` and the text have its number and the choices for `answer_evaluation` ([waiting.md](waiting.md)) |
| `evaluationNotWaiting` | `answer_evaluation` for a wait that is over: `ended` says how that evaluation ended, once it has |
| `badRequest` | An argument that does not fit; from `answer_evaluation`, a choice that does not fit, the evaluation waiting as before |
| `compileFailed` | A method or a header did not compile or parse; the position and the expected token |
| `stale` | The target changed since the `base` given: read it again |
| `dependenciesChanged` | The gate: notices came first and head this reply; the call was not carried out (more may wait: `noticesWaiting`) |
| `declined` | The user kept the other writer's version, under `theirs`; nothing written |
| `approvalUnavailable` | The client shows no approval dialog and no browser page serves the image; nothing written |
| `approvalPending` | The approval waits in the image's browser page under its number (`approval`); nothing written: the user answers it there, then call again with the same arguments |
| `approvalExpired`, `approvalTimedOut` | The user's answer is gone, used or never came; nothing written |
| `awaitingApproval` | A write of this workspace waits for the user's answer |
| `refused` | Refused before effect, the fix in the text: a kernel change under a project, among others |
| `notFound` | No such class, method, package, workspace or handle |
| `tooLong` | The export is longer than a reply holds; the text says where to read it: the project's files, or class by class |
| `closed` | The workspace was closed: open another |

A malformed call (a missing required argument, an unknown tool) is a protocol error instead, which
Claude Code shows as the call's failure.

## `image_info`

```json
{"release": "0.11.0", "statement": "ManyTalk 0.11.0 (the reference language, stages 1 to 6, Level 0 disabled)",
 "executor": "reference", "workers": 1, "levelZero": "disabled", "toolset": 2,
 "project": "Shapes", "applicationPackages": ["Shapes", "Shapes-Tests"],
 "writeGrant": "/path/to/shapes/src", "writeGrantHolder": "this endpoint and the browser tabs",
 "watch": false, "approval": "call", "approveIn": "any", "note": null,
 "changesNotWritten": [], "writesOwed": [], "changesLost": 0,
 "workspaces": [{"workspace": "we5b21c3c26f23876", "name": "try", "session": 1,
                 "evaluating": false, "idleSeconds": 1, "notices": 0,
                 "watching": false, "awaitingApproval": false}],
 "workspaceLimit": 8, "profile": "all", "transport": "stdio", "...": "..."}
```

`changesNotWritten` lists the changes made by evaluation that no file holds; `writesOwed` what was saved
and could not be written yet, gone when the image ends: tell the user; `changesLost` counts
change records the endpoint could not follow. `note` says when the server runs without a project.
`diverged` lists the files that changed on disk with their targets, 50 at most. Of more, after a branch was
switched, `divergedMore` counts the rest, and `divergedByPackage` has the `files` and `changes` of each package.

## Browsing

`method_source` (`workspace`, `class`, `side`, `selector`), its `base` the token a write takes
back:

```text
"Square >> area, category 'measuring', base 'm0.2282386112'"
area
	^ side * side
```

`describe_class` answers the Tonel header, the comment, then each side's protocols with their
selectors:

```text
Class {
	#name : #Square,
	#superclass : #Shape,
	#kind : #value,
	#fields : [ #side ],
	#constraints : { #side : #number },
	#category : 'Shapes'
}
"A square with a side length, a value: two squares of one side are equal."
instance side:
  accessing: side
  measuring: area
  testing: isSquare
class side:
  instance creation: side:
```

`implementors` and `senders` answer a page of methods (`from`, `limit`, `total`), each with its
`package`, `class`, `side`, `protocol` and `selector`; an extension shows its `*Package` protocol
under the kernel's package. `list_packages` and `list_classes` answer pages too. In all five `next` is there when
more follow, and is the `from` of the next page; without it you have the end. A page has fewer rows than `limit` where
they would not fit into a reply. `find_class` answers matches with their packages.

## Evaluating

`open_workspace`:

```text
workspace we5b21c3c26f23876 (try, session 1)
```

`evaluate`, a value without state, then an object with state (its handle), then a failure:

```text
9
(a SmallInteger)
```

```text
a Square
(a Square), handle 1
```

```text
evaluationFailed: Message not understood: perimeter
  in Square >> doesNotUnderstand:, line 4: ^ (MessageNotUnderstood new) message: aMessage; receiver: self; «signal»
  in UndefinedObject >> DoIt, line 1: «(Square side: 3) perimeter»
```

A doit the compiler refuses:

```text
evaluationFailed: CompilationError: 1:37: `t` is assigned inside a block, but a temporary without
`var` gets its value in a statement of its own scope: declare `| var t |` if its value changes
```

With `waitAtError: true` a failure that leaves a choice is no error: the reply has `waiting`, and the
evaluation goes on as `answer_evaluation` says. Its text and structure: [waiting.md](waiting.md).

`inspect` (`workspace`, `handle`) answers the object (class, kind, hashes, descriptor), its fields
— each with a print string, a class and, for an object with state, a handle of its own —, a page of
its indexed elements, and its owner, labelled an implementation observation.

A reply to a call that names a workspace begins with its notices — other writers' changes to what
it read or watches —, then the call's own result (structured `notices`):

```text
Notices: other writers changed code this workspace took into account — read it again before you build on it:
  Square >> area changed by the browser (session 3) at 10:42:05 UTC (seq 12), base now m14.3915223790; its source now:
      area
      	^ side * side * 1
```

More than 30 files that changed on disk at once are one notice, `kind: "disk"`: `files` and `returned`, how many changed and
how many came back, and `packages` with the `files` of each. The image is unchanged then, and `adopt_changes` takes them in.
More than 30 changes that came in from the disk are one as well, `kind: "takenIn"`, with their `count` and `packages`: read
again what you build on. `untold` counts those for which there was no room, another writer's perhaps among them.

`notRegistered` in a reply says that no notice will tell of a later change to what you read or wrote with this call. Your next
step is held once. Read it again before you build on it.

`adopt_changes` of more than 50 files answers how many came in, `adopted` and `adoptedByPackage`, and under `files` only the
others, with their `state`. `refused`, `remaining` and `warnings` end after 50; `refusedMore` and so on count the rest.

A refusal with `questions` about variables: ask the user, and call again with `renamed` and `removed` for these classes.
`questionsMore` counts those that come then. Send all answers each time.

The heap's low-space level heads a reply too, at most one notice of the present state however
many changes came between two calls (`kind: "lowSpace"`, with `state`, `since`, `episodes`,
`criticals`, `liveWords`, `boundWords`, `lowestRoomWords`; ADR-032 E.11.10). It holds no call:

```text
Notices:
  low space: 82 % of the heap's bound live after a collection (37.0 of 45.1 MiB; episode 2)
```

## Changing code

`save_method`, a new method, then an extension of a kernel class:

```json
{"selector": "perimeter", "category": "measuring", "epoch": 1, "base": "m1.1838120113",
 "warnings": [], "written": ["Shapes/Square.class.st"]}
```

```json
{"selector": "isCube", "category": "*Shapes", "epoch": 3, "base": "m3.2091145377",
 "warnings": [], "written": ["Shapes/Integer.extension.st"]}
```

`written` names the files relative to the sources root. Refusals:

```text
stale: Square >> area changed since your base (the browser (session 3) at 10:42:05 UTC): read it
again (method_source) and write on the new base
```

A save over a version another writer made is asked of the user first, in a dialog the image shows;
`keep` answers:

```text
declined: the user kept the other version (accept): nothing was written. Their version is under
theirs: read it, merge if the user wants, and tell the user
```

```text
refused: a method filed under testing in Integer would belong to the kernel's package
Kernel-Numbers, whose files a project never writes: file it under an extension
category of an application package (*Shapes), which writes it to that package's
Integer.extension.st
```

```text
refused: Integer >> printString would override Object >> printString, a method of the kernel's
package Kernel-Objects: an extension of a kernel class adds only a selector the class does not
understand from the kernel, … Choose a selector of your own
```

`define_class` (`package`, `definition`, `comment`, `methods`):

```json
{"package": "Shapes", "name": "Circle", "kind": "value", "version": 1, "epoch": 8,
 "change": "classDefined", "written": ["Shapes/Circle.class.st"], "warnings": []}
```

`classify_class` before a header changes:

```json
{"kind": "descriptorChanging", "properties": ["fields", "equalityKey", "constraints"],
 "newVersionPossible": true, "subclasses": [], "reason": null, "objects": null,
 "text": "a descriptor-changing change of Square (fields, equalityKey, constraints): never applied to the existing class; a new version applies it"}
```

`define_class` of a class that exists, with a new instance variable and the methods that use it:

```json
{"package": "Bank", "name": "Account", "kind": "identity", "version": 1, "epoch": 31,
 "change": "classChanged", "variables": ["currency"], "objects": 12408,
 "written": ["Bank/Account.class.st"], "warnings": []}
```

`remove_class` deletes no file, and counts the methods that still refer to the removed class
(`retiredReferences`, a warning when there are any):

```json
{"epoch": 9, "written": [], "retiredReferences": 0,
 "warnings": ["Shapes/Circle.class.st was not deleted: remove it by hand (the sources writer replaces files and deletes none)"]}
```

`class_references` answers, apart from the methods that refer to the class, those still compiled
against a removed class of its name, each with the removed version; saving one again with its
source rebinds it:

```json
{"name": "Circle", "total": 0, "from": 1, "limit": 100, "methods": [], "retiredTotal": 1,
 "retired": [{"class": "ShapeCatalog", "side": "instance", "selector": "unit", "package": "Shapes",
   "protocol": "accessing", "retiredVersion": {"name": "Circle", "version": 1, "identityHash": 1234}}],
 "retiredText": "1 method refers to a retired version of Circle — a class of that name removed since, whose binding their compiled code keeps (section 28.6.2, 28.6.6) —, not to the class bound to Circle: save each again with its source to rebind it to the bound class (class_references lists them under retired)"}
```

## Testing

`run_tests` (`workspace`; by default the application's tests):

```text
5 tests: 4 passed, 0 failed, 1 errors, 0 skipped in 269 ms (each test limited to 10000 ms)
ERROR Shapes-Tests.ShapesTest>>testPerimeter: #MessageNotUnderstood
  in Square >> doesNotUnderstand:
  in ShapesTest >> testPerimeter
```

Its structured content: `passed`, `failed`, `errors`, `skipped`, `selected`, `listed`, `unlisted`,
`limitMillis`, `millis`, and `tests`, each `{ name, outcome, message, stack, millis }`, the tests
that did not pass first.

## The transcript and the diagnostics

`transcript` (`since`, the cursor a previous reply answered as `next`) answers the text the image
printed — from any process — and the next cursor. `diagnostics` answers one view's records under
an `observation` label: implementation observations that decide nothing
(`manytalk:diagnostics`).
