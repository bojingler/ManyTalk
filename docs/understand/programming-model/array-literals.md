# Array literals and Arrays

*Not one of the examples of spec §33.6. Executable form: `ArrayLiteralTest` in
`corpus/Conformance-Values/` (§1.11; [ADR-042](../../maintain/adr/ADR-042-array-literals-are-values.md)).*

`#(1 2)` and `{ 1. 2 }` print alike and answer the same questions, but they are two kinds of thing. The
literal is a **value**, as `'text'` and `#symbol` are. The brace expression makes a new **mutable
Array** each time it runs, an object with an owner and a state.

| | `#(1 2)` | `{ 1. 2 }` |
|---|---|---|
| Class | `LiteralArray` | `Array` |
| Compared with a second one written elsewhere | `=` and `==` | `=`, not `==` |
| `at: 1 put: 9` | `ImmutableError` | stores |
| Into another process or an actor | crosses, and arrives `==` | refused while a process owns it |
| Elements | numbers, characters, Symbols, Strings, ByteArrays, `nil`, `true`, `false`, further literals | any object |
| As a key or a member of a Set | found by any literal with the same elements | found by an Array with the same elements |

## The two are never equal

A value and an object with a state are never `=` (§1.1), in either direction and whatever they hold:

```smalltalk
#(1 2) = { 1. 2 }.                                  "false"
(#(1 2) collect: [ :each | each * 2 ]) = #(2 4).    "false: collect: answers an Array"
```

Nothing signals here, so this is the comparison to look for in code written before 0.10.0.

## What to write

Decide which of the two you expect, and compare with that one:

```smalltalk
| answer |
answer := #(1 2) collect: [ :each | each * 2 ].
answer = { 2. 4 }.                  "true"
answer = #(2 4) asArray.            "true"
answer asLiteralArray = #(2 4).     "true"
```

**A test writes the first or the second form** where the answer is an Array: `self assert: #(2 4)
asArray equals: answer`. It then fails when the answer is no Array, as it should. It writes a plain
literal where the answer is a literal: the names of a `CapturePlan`, a table that a method returns as
written. For nested arrays the outer one is a brace expression: `{ #(1 2) asArray. #(3 4) asArray }`.

When both sides print alike, the failure names the classes: `Expected #(2 4) (LiteralArray) but was
#(2 4) (Array)`. Where only an element differs, it names that one: `element 2 is #(4) (Array), not #(4)
(LiteralArray)`.

- `asArray` answers a new mutable Array, so it allocates: in the region that is selected, if one is.
- `asLiteralArray` answers the literal. It converts one level: an Array inside is an error
  (`ValueConstructionError`), never turned into a value behind the back of whoever still changes it.
- `isArray` is true of both; `isKindOf: Array` of the mutable one alone.
- A method that answers an Array answers `Array new: 0` when there is nothing, not `#()`: its callers
  compare the answer.

## Finding the places

`python3 -B tools/literal_arrays.py <sources>` lists the assertions, comparisons, keys and class tests
that a literal takes part in, in a project's Tonel files, also as an element of a brace expression:
`{ name. #(1 2) } equals: answer`. With `--observe` it writes a copy whose
tests report what each literal met, and with `--convert` it rewrites the assertions from that report.
What no test reached it leaves alone and lists. A literal your test hands to a helper of its own is
not listed: run the converted tests, and the message of the failure names the two classes.
