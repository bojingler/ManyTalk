# What the tools answer

Read this when a reply's shape matters: which field to take, what an error tag means. Each tool
answers a text for the model and the same as structured content; the examples below are the texts
of a real session over a small project, `Shapes` (a value class `Square`, a test package), with
the paths shortened. Every argument is in [tools.md](tools.md).

## Errors

A tool that fails answers an error whose text begins with its tag:

| Tag | Meaning |
|---|---|
| `evaluationFailed` | The evaluation signalled an error, or did not compile (`CompilationError: …`); the text, then the logical stack, innermost frame first |
| `compileFailed` | A method or a header did not compile or parse; the position and the expected token |
| `stale` | The method changed since the `epoch` given: read it again |
| `refused` | Refused before effect, the fix in the text: a kernel change under a project, among others |
| `notFound` | No such class, method, package, workspace or handle |
| `closed` | The workspace was closed: open another |

A malformed call (a missing required argument, an unknown tool) is a protocol error instead, which
Claude Code shows as the call's failure.

## `image_info`

```json
{"release": "0.5.0", "statement": "ManyTalk 0.5.0 (the reference language, stages 1 to 6, Level 0 disabled)",
 "executor": "reference", "workers": 1, "levelZero": "disabled", "toolset": 1,
 "project": "Shapes", "applicationPackages": ["Shapes", "Shapes-Tests"],
 "writeGrant": "/path/to/shapes/src", "note": null,
 "changesNotWritten": [], "changesLost": 0,
 "workspaces": [{"workspace": "we5b21c3c26f23876", "name": "try", "session": 1,
                 "evaluating": false, "idleSeconds": 1}],
 "workspaceLimit": 8, "profile": "all", "transport": "stdio", "...": "..."}
```

`changesNotWritten` lists the changes made by evaluation that no file holds; `changesLost` counts
change records the endpoint could not follow. `note` says when the server runs without a project.

## Browsing

`method_source` (`class`, `side`, `selector`):

```text
"Square >> area, category 'measuring', epoch 0"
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
	#equalityKey : [ #side ],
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
under the kernel's package. `find_class` answers matches with their packages.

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
  in Square >> doesNotUnderstand:
  in UndefinedObject >> DoIt
```

A doit the compiler refuses:

```text
evaluationFailed: CompilationError: 1:37: `t` is assigned inside a block, but a plain temporary
is bound by an assignment statement of its own scope (ADR-012 §2): declare `| var t |` for a
mutable cell
```

`inspect` (`workspace`, `handle`) answers the object (class, kind, hashes, descriptor), its fields
— each with a print string, a class and, for an object with state, a handle of its own —, a page of
its indexed elements, and its owner, labelled an implementation observation.

A reply to a call that names a workspace ends with the changes made elsewhere since its last
call:

```text
Changes made elsewhere since this workspace's last call:
  methodAdded Square >> perimeter (epoch 1)
  methodChanged Square >> area (epoch 2)
```

## Changing code

`save_method`, a new method, then an extension of a kernel class:

```json
{"selector": "perimeter", "category": "measuring", "epoch": 1, "warnings": [],
 "written": ["Shapes/Square.class.st"]}
```

```json
{"selector": "isCube", "category": "*Shapes", "epoch": 3, "warnings": [],
 "written": ["Shapes/Integer.extension.st"]}
```

`written` names the files relative to the sources root. Refusals:

```text
stale: the method changed in the image since its source was loaded: revert to load it, or save
again with the epoch answered here to overwrite it
```

```text
refused: a method filed under testing in Integer would belong to the kernel's package
Kernel-Numbers, whose files a project never writes (ADR-035 B.5): file it under an extension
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
 "newVersionPossible": true, "subclasses": [],
 "text": "a descriptor-changing change of Square (fields, equalityKey, constraints): never applied to the existing class (§28.6.1); a new version applies it (§28.6.2)"}
```

`remove_class` deletes no file:

```json
{"epoch": 9, "written": [],
 "warnings": ["Shapes/Circle.class.st was not deleted: remove it by hand (the sources writer replaces files and deletes none)"]}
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
