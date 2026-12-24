# Class-side state: sealing and the five forms

Detail for `manytalk:language` section 5. The runnable doits define a class through
`PackageManager`, the path `define_class` takes, because a class defined at run time is sealed
exactly as an application's class is in the build's load step; in a project, write the class file
or use `define_class`.

## When a class side is sealed

Every class variable (`#classVars`, shared by the class and its subclasses) and class-side
instance variable (`#classInstVars`, one per class) has exactly one form, and a declaration
without a form word is a **constant**. Constants are bound by the class-side `initialize` and
sealed when it returns:

- the kernel's classes in the kernel's boot, when the release's image is built;
- an application's classes in the load step of `manytalk build --project` (and of every command
  that builds the project's image: `run`, `test`, `serve`, `mcp`): after the kernel's boot, in
  ordinary processes, package by package in load order, superclasses first. A failing
  `initialize` fails the build with its error;
- a class defined by `define_class` while the image runs: when its class-side `initialize` returns,
  before its name is bound; a new version likewise.

After that no ordinary execution stores into a constant: an assignment in any method, a doit or a
reflective `classVarNamed:put:` fails with `ImmutableError` and leaves the value. An existing class
never runs its `initialize` again; a new version runs its own.

```smalltalk run
| counter |
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Counter, #superclass : #IdentityObject, ',
        '#classVars : [ ''Limit'', ''var Hits'' ], #category : ''Sketch'' }'
    comment: 'Counts hits up to a limit; Hits is written by hit.'
    newVersion: false
    methods: {
        { #class. 'initialize Limit := 3. Hits := 0'. 'class initialization' }.
        { #class. 'hit Hits := Hits + 1. ^ Hits'. 'counting' }.
        { #class. 'limit ^ Limit'. 'accessing' } }).
counter := Smalltalk at: #Counter.
counter hit; hit.
{ counter hit. counter limit. RuntimeDiagnostics isSealed: counter }
"=> #(3 3 true)"
```

```smalltalk refused
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Counter, #superclass : #IdentityObject, ',
        '#classVars : [ ''Limit'' ], #category : ''Sketch'' }'
    comment: 'A limit.'
    newVersion: false
    methods: {
        { #class. 'initialize Limit := 3'. 'class initialization' }.
        { #class. 'raise Limit := Limit + 1'. 'accessing' } }).
(Smalltalk at: #Counter) raise
"=> ImmutableError"
```

## What a constant may hold

A class-side binding is reachable from every process, so it holds only data every process may
share: numbers, Characters, Strings, Symbols, completed values, array literals among them, classes, an Array
of such made read-only (`(… collect: […]) asReadOnlyCopy`), shared references, actor references.
An application's `initialize` runs in an ordinary process, so a fresh identity object it makes
(`OrderedCollection new`, `Dictionary new`, an instance of an identity class) is refused at the
store with `BoundaryViolation`, and the build fails naming the method. A table is an array literal
or a read-only Array of values; a registry with writers is an actor (`manytalk:concurrency`).

```smalltalk refused
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Registry, #superclass : #IdentityObject, ',
        '#classVars : [ ''Entries'' ], #category : ''Sketch'' }'
    comment: 'A registry.'
    newVersion: false
    methods: { { #class. 'initialize Entries := OrderedCollection new'. 'class initialization' } })
"=> a class defined at run time may hold only shareable data in its class-side bindings"
```

There is no lazy initialisation: the classic `^ Default ifNil: [ Default := … ]` stores after the
seal and fails.

```smalltalk refused
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Registry, #superclass : #IdentityObject, ',
        '#classVars : [ ''Default'' ], #category : ''Sketch'' }'
    comment: 'A registry.'
    newVersion: false
    methods: { { #class. 'default ^ Default ifNil: [ Default := #fresh ]'. 'accessing' } }).
(Smalltalk at: #Registry) default
"=> ImmutableError"
```

Instead: compute the value in `initialize` when it is cheap and shareable; declare
`'once Default := [ … ]'` when it is shareable but should be computed by its first reader; declare
`'local Default := [ self new ]'` when each process may have its own mutable default; put it behind
an actor when processes must share one mutable object.

## Globals

Every global binding is sealed too: the class names, `Transcript`, `Processor`, `Smalltalk`. An
assignment to a global fails; there are no mutable globals.

```smalltalk refused
Transcript := nil
"=> ImmutableError"
```

## The five forms

| Form | Declared | Read | Store | Holds | Inside a child process |
|---|---|---|---|---|---|
| constant | `'Limit'` | a plain load | fails (`ImmutableError`) | shareable data | the same value |
| write-once | `'once Answer := [ … ]'` | the first read evaluates the rule, later reads the value | the first store wins, later ones fail | shareable data | the same value |
| write-once, no rule | `'once Settings'` | the value; before the first store `UnboundBinding` | as above | shareable data | the same value |
| shared cell | `'var Hits'` | one shared access | one shared access | shareable data | the same cell |
| process-local | `'local Unit := 1'` | this process's value | this process's value | anything the process may hold | its own value, from the rule |
| dynamic | `'dynamic Mode := #normal'` | the innermost binding of this extent, else the default | a compile error | a value of the extent | inherits the extent |

A form word goes before the name inside the entry string, the rule after `:=`: a literal or a
block, parenthesised when it is a message. The forms apply to `#classVars` and `#classInstVars`
alike. Without a rule a `local` starts at `nil`.

**Standard Smalltalk first.** Each form is a constant holding a facility, which methods use
through `value` and `value:`. The header word is a shortcut: the compiler turns a read of the
plain name into `value` and a store into `value:`, the code the standard form compiles to:

| Header entry | The facility the constant holds | A read `X` | A store `X := v` |
|---|---|---|---|
| `'once Answer := [ 6 * 7 ]'` | `WriteOnce rule: [ 6 * 7 ] asSafeCallable` | `Answer value` | `Answer value: v` |
| `'local Cache := [ Dictionary new ]'` | `ProcessLocal fresh: [ Dictionary new ] asSafeCallable` | `Cache value` | `Cache value: v` |
| `'local Unit := 1'`, `'local Count'` | `ProcessLocal default: 1`, `ProcessLocal default: nil` | `Unit value` | `Unit value: v` |
| `'dynamic Mode := #normal'` | `DynamicBinding default: #normal` | `Mode value` | refused |

The build makes these facilities from the header and binds them through a generated class-side
method, `initializeDeclaredBindings` (shown as derived), before the class-side `initialize` runs.
**In an application only the header form works**: the facility made by hand in `initialize` is a
fresh object of an ordinary process, refused like any other.

```smalltalk refused
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Settings, #superclass : #IdentityObject, ',
        '#classVars : [ ''Mode'' ], #category : ''Sketch'' }'
    comment: 'Settings.'
    newVersion: false
    methods: {
        { #class. 'initialize Mode := DynamicBinding default: #normal'. 'class initialization' } })
"=> may hold only shareable data in its class-side bindings"
```

The header forms at work: a `local` keeps each process's value (a future starts from the rule),
a `dynamic` binding reaches the work started inside its extent, a `once` is computed by its first
reader.

```smalltalk run
| settings |
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Settings, #superclass : #IdentityObject, #classVars : [ ',
        '''local Unit := 1'', ''dynamic Mode := #normal'', ''once Answer := [ 6 * 7 ]'' ], ',
        '#category : ''Sketch'' }'
    comment: 'Settings in the three facility forms.'
    newVersion: false
    methods: {
        { #class. 'unit ^ Unit'. 'accessing' }.
        { #class. 'unit: aNumber Unit := aNumber'. 'accessing' }.
        { #class. 'mode ^ Mode'. 'accessing' }.
        { #class. 'mode: aSymbol during: aBlock
            ^ Mode value: aSymbol during: aBlock'. 'accessing' }.
        { #class. 'answer ^ Answer'. 'accessing' } }).
settings := Smalltalk at: #Settings.
settings unit: 2.
{ settings unit. [ settings unit ] future value.
  settings mode: #quiet during: [ { settings mode. [ settings mode ] future value } ].
  settings mode.
  settings answer }
"=> #(2 1 #(#quiet #quiet) #normal 42)"
```

A store into a `dynamic` name does not compile, and a second store into a bound `once` fails:

```smalltalk refused
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Settings, #superclass : #IdentityObject, ',
        '#classVars : [ ''dynamic Mode := #normal'' ], #category : ''Sketch'' }'
    comment: 'Settings.'
    newVersion: false
    methods: { { #class. 'mode: aSymbol Mode := aSymbol'. 'accessing' } })
"=> cannot store into Mode: it is a dynamic binding"
```

```smalltalk refused
| settings |
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Settings, #superclass : #IdentityObject, ',
        '#classVars : [ ''once Answer := [ 6 * 7 ]'' ], #category : ''Sketch'' }'
    comment: 'Settings.'
    newVersion: false
    methods: {
        { #class. 'answer ^ Answer'. 'accessing' }.
        { #class. 'answer: x Answer := x'. 'accessing' } }).
settings := Smalltalk at: #Settings.
settings answer.
settings answer: 7
"=> the write-once cell is already bound"
```

## Choosing a form

- **Constant**: defaults, tables, configuration known when the class loads.
- **once**: a value computed on first use, then fixed, and shareable: the rule runs in the reading
  process, and if two processes race, one result wins and both answer it. The rule answers
  shareable data: a value from a factory (`'once Zero := [ self amount: 0 currency: ''EUR'' ]'`
  in a value class), a String, a number. An identity object, such as `[ self new ]` of an identity
  class, fails at the first read with `BoundaryViolation`; a value class has no `new`. If the rule
  fails, the binding stays unbound and the reader gets the error. The rule may do what a transaction
  may do, whoever reads first: a file, a socket, the clock, a random number, an actor send, a
  `future` or a new region in it signals `TransactionEffectError`, and so does a task scope. A
  rule that reads its own unbound binding gets `RecursiveInitialization`.
- **once without a rule** (`'once Settings'`): a value that needs such an effect, or that the start
  of the program provides: ordinary code computes it and makes the first store,
  `Settings := self readSettings`. A read before that signals `UnboundBinding`;
  `self classVarIsBound: 'Settings'` asks without reading.
- **var**: a small piece of shared mutable state with a named writer, written in the class comment.
  Each read or store is atomic; `Hits := Hits + 1` is a read and a store, atomic only inside
  `Transaction atomic:` (`manytalk:concurrency`). Stores accept shareable values only.
- **local**: per-process caches and settings. Each process that reads it first gets the rule's
  value (`[ Dictionary new ]` makes one Dictionary per process); a store changes only the storing
  process's value. The rule is ordinary code of the reading process and may perform any effect
  outside a transaction; one that reads its own binding before storing into it gets
  `RecursiveInitialization`.
- **dynamic**: context for a piece of work and everything it starts (a current request, a mode):
  `Mode value: x during: [ … ]`, never a store.
- **A service**: several writers, or effects (a registry, a log, a connection pool): an actor that
  owns the state, reached through a constant holding its reference.

## A class with every form

```tonel
"Settings of the shop. Limit is a constant; Hits counts the hits, written by hit; Unit is each
process's own unit; Mode is bound for the extent of a block; Answer is computed by its first
reader."
Class {
	#name : #Settings,
	#superclass : #IdentityObject,
	#classVars : [
		'Limit', 'var Hits', 'local Unit := 1', 'dynamic Mode := #normal',
		'once Answer := [ 6 * 7 ]' ],
	#category : 'Shop'
}

{ #category : #'class initialization' }
Settings class >> initialize [
	Limit := 10.
	Hits := 0
]

{ #category : #accessing }
Settings class >> hit [
	Hits := Hits + 1
]

{ #category : #accessing }
Settings class >> unit: aNumber [
	Unit := aNumber
]

{ #category : #accessing }
Settings class >> mode: aSymbol during: aBlock [
	^ Mode value: aSymbol during: aBlock
]

{ #category : #accessing }
Settings class >> report [
	^ { Limit. Hits. Unit. Mode. Answer }
]
```

Built in a project, `Settings hit; hit. Settings unit: 5. Settings report` answers
`#(10 2 5 #normal 42)`; inside `Settings mode: #quiet during: [ Settings report ]` the mode is
`#quiet`.
