# Example 17 — Explicit omission of a working object without retaining a hidden reference

Spec: §33.6 item 17, §18.1, §19.5, §19.11.1, §19.11.6, §19.11.8. Executable form:
`corpus/Examples-ProgrammingModel/Example17OmittedWorkingObject.class.st` (matrix row
E-33.6-17), with the fixtures `ExampleImporter` and `ExampleImportFailure`. Run it with
`manytalk test --filter Example17`.

## A failure with a working object

An importer stores a batch of `key -> amount` rows into an owned table and keeps the rows it took
in a working collection. At a row without an amount it fails, and its exception carries the line,
the row — and the working collection, which a handler near the failure may want to inspect:

```smalltalk
ExampleImporter class >> import: aBatch into: aTable working: aCollection [
    aBatch doWithIndex: [ :row :line |
        row value isNil ifTrue: [
            ^ (ExampleImportFailure line: line row: row working: aCollection)
                signal: 'a row without an amount' ].
        aTable at: row key put: row value.
        aCollection add: row ].
    ^ aCollection size
]
```

The working collection is an `OrderedCollection`: a mutable identity object, which no escape
schema can export (§19.5, §19.11.4). The schema does not leave it unaccounted for either — every
stored field must be declared or omitted (§19.11.1) — it omits it **explicitly**, with the default
a reconstruction installs:

```smalltalk
#escapeSchema : { #tag : #ExampleImportFailure, #delivery : #typed,
    #fields : { #messageText : #immutableText, #line : #scalar, #row : #completedValue },
    #omitting : { #signalContext : nil, #workingRows : nil } }
```

The omission is published with the schema: `(ExceptionEscapeSchema for: ExampleImportFailure)
omissions` holds the pair `{ #workingRows. nil }`, an Array.

## Inside the failing domain: the whole exception

Inside the transaction the exception is the application's own object. A handler there reads the
working collection like any field, handles the failure — handling does not abort (§18.1) — and
the transaction commits what was imported:

```smalltalk
imported := Transaction atomic: [
    [ ExampleImporter import: { #a -> 1. #b -> 2. #c -> nil } into: table ]
        on: ExampleImportFailure
        do: [ :e | e return: (e workingRows collect: [ :each | each key ]) asArray ] ].
imported.      "#(#a #b)"
table size.    "2"
```

## Across the boundary: the declared default, and no path back

Unhandled inside, the failure crosses the abort boundary. The encoder never reads the omitted field
(§19.11.6: "the runtime does not inspect or retain an omitted field's contents"); the
reconstruction is typed, with the message text, the line and the row, and the omitted field holds
the declared default:

```smalltalk
caught := [ Transaction atomic: [ ExampleImporter import: batch into: table ] ]
    on: ExampleImportFailure
    do: [ :e | e return: e ].
caught line.          "3"
caught row.           "#c -> nil"
caught workingRows.   "nil — the declared default"
table isEmpty.        "true — the abort undid the import"
```

"Without retaining a hidden reference" is checked two ways:

- **The working collection of the attempt.** `import:into:` allocates it inside the attempt, so it
  is discarded with the attempt (§19.5). After `RuntimeDiagnostics collectGarbage` the
  reconstruction is whole; a reference into discarded storage would be cleared by that collection,
  which the runtime asserts never happens in debug builds (ADR-019 B.7).
- **A working collection of the caller.** With `import:into:working:` the caller passes its own
  collection from before the transaction — an object the receiving domain owns and could hold as
  a surviving reference (§19.4). It survives, emptied again by the rollback, and no slot of the
  reconstruction refers to it: an omitted field is not a surviving reference.

```smalltalk
rows := OrderedCollection new.
caught := [ Transaction atomic: [ ExampleImporter import: batch into: table working: rows ] ]
    on: ExampleImportFailure do: [ :e | e return: e ].
rows isEmpty.                                                         "true"
((1 to: caught class allInstanceVariableNames size)
    collect: [ :i | caught instVarAt: i ]) noneSatisfy: [ :each | each == rows ].   "true"
```

## Why this matters

Failures often hold context that is useful where they happen and dangerous anywhere else: a
working buffer, a parse tree, a closure that would retry. Omission lets a failure describe itself
across a restricted boundary without exporting that context and without leaving an unseen path to
it (§19.11.6: omission "does not authorize a hidden reference to the omitted data"). A required
field that cannot be exported is a different matter: it is never silently omitted, and the
delivery becomes descriptive instead — example 18.
