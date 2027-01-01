# Classic behaviour the kernel lacks or changes

ManyTalk's kernel keeps the familiar names but is written for ManyTalk; it is not an import of a
classic library. Where classic behaviour is deliberately absent, a later compatibility parcel may
re-create it; that parcel is planned, not part of this release, so converted code uses the
ManyTalk form. Every row below holds for this release.

## Text, collections and literals

| Classic | ManyTalk | Write instead |
|---|---|---|
| `String new: 5`, then `at:put:` | a String is a value: `at:put:` is not understood | build text with `StringBuilder` |
| `WriteStream on: String new`, `String new writeStream` | a String is a value: both answer a `StringBuilder` (so do `WriteStream with: 'abc'`, seeded, and `String streamContents:`), whose `contents` is the String; `ReadWriteStream on: String new` answers a `TextReadWriteStream`, which reads back | nothing to change; `StringBuilder new` names the builder directly |
| `#(1 2 3) at: 1 put: 9` | an array literal is a value (`ImmutableError`), and so is its `copy` | `#(1 2 3) asArray`, `Array new: n`, a brace array `{ 1. 2. 3 }` |
| `(aCollection collect: […]) = #(2 4)` is true | false, and nothing signals: a literal (`LiteralArray`) equals literals only, the answer is an `Array` | `… = #(2 4) asArray`, `… = { 2. 4 }`, or `… asLiteralArray = #(2 4)`; in a test `self assert: #(2 4) asArray equals: …` |
| `x isKindOf: Array`, `x class == Array` for a literal | false: its class is `LiteralArray` | `x isArray`, true of both |
| `#abc = 'abc'` is true in Pharo | a Symbol never equals a String | compare `aSymbol asString = aString`, or Symbols with Symbols |
| in-place `sort`, `sort:` | nothing sorts in place; `SortedCollection`, `asSortedCollection`, `asSortedCollection:` keep a collection in its sort block's order and refuse positional adds (`addFirst:`, `at:put:`) | `sorted`, `sorted:` answer a new Array; a `SortedCollection` keeps one sorted |
| `(1 to: 3) == (1 to: 3)` is false | an `Interval` is a value: true | nothing to change, unless code relied on identity |
| `aStream select: […]`, `collect: […]` answering a collection | lazy streams that read the source as they are read | `upToEnd` to materialise |
| `do:` on a fresh `WriteStream` silently does nothing | a put-only stream refuses `do:`, `next`, `collect:`, `select:` | `ReadWriteStream` to read back what was written |
| `aDictionary collect:` answering a `Bag` (VisualWorks) | a Dictionary with the same keys (ANSI, Pharo) | `aDictionary values collect:` for the values' collection |
| an extension that adds `sum`, `max`, `ifEmpty:`, `copyReplaceAll:with:` or the like to the kernel's collections | the kernel has them (`Bag`, `Stack`, `sum`, `detectMax:`, `ifEmpty:ifNotEmpty:`, `copyReplaceAll:with:`, `join:`, `format:`, …): `save_method` refuses the extension as an override | delete the extension and use the kernel's method |

```smalltalk run
| builder |
builder := StringBuilder new.
#(#a #b #c) do: [ :each | builder nextPutAll: each ] separatedBy: [ builder nextPutAll: ', ' ].
{ builder contents.
  #(3 1 2) sorted: [ :a :b | a > b ].
  #(1 2 3) inject: 0 into: [ :a :b | a + b ] }
"=> #('a, b, c' #(3 2 1) 6)"
```

## Processes, time and identity tricks

| Classic | ManyTalk | Write instead |
|---|---|---|
| `[ … ] fork`, `Processor yield` loops | `fork` is not understood | `[ … ] future`, `Task execute:`, a `TaskScope`, an actor (`manytalk:concurrency`) |
| `Semaphore`, `Mutex`, `Delay` | not defined: the compiler reports an undeclared variable | futures and their `value`, actors, `SharedQueue`, `Transaction atomic:` |
| a `Dictionary` shared between processes under a lock | an identity object belongs to one process or actor | `SharedDictionary`, or an actor owning the `Dictionary` |
| `Date today`, `Time now` | not kernel globals in this release | pass time in from outside, or keep it out of the converted core |
| `Random new` anywhere | `Random` is in the kernel: `Random new` seeds from the system's entropy and is refused inside a transaction; `Random seed: n` draws the same everywhere | create the generator outside the transaction, or seed it |
| `become:` | refused ("This message is not appropriate for this object") | build new objects and replace references explicitly |
| `addDependent:`, `changed:`, `update:` | no dependents mechanism | explicit subscribers, an actor that publishes |
| `finalize`, weak registries that run code when an object dies | no finalization; `whenUnreachableDo:` signals `CapabilityUnavailable` | close resources explicitly (`ensure:`, a `close` method) |
| redefining a class changes it in place | an instance variable added last reaches the instances that exist, holding `nil`; any other change of the layout is a new version, and old instances keep the old class | `classify_class`, `define_class`, with `newVersion` where it is one (`manytalk:language`) |

```smalltalk refused
| lock |
lock := Semaphore forMutualExclusion.
lock critical: [ 3 ]
"=> undeclared variable Semaphore"
```

## Globals and class-side state

| Classic | ManyTalk | Write instead |
|---|---|---|
| `Smalltalk at: #Config put: aDictionary` at run time, a method assigning a global | every global is sealed; a mutable object cannot be bound (`BoundaryViolation`) | a class-side constant, a form (`once`, `local`, `dynamic`), or an actor |
| class variables any process rebinds, lazy `ifNil:` initialisation | sealed constants, `var` cells for shareable data only | the forms of `manytalk:language` section 5 and SKILL.md step 4 |
| a class-side `initialize` storing `Dictionary new` or `OrderedCollection new` | refused in an application's load step | a literal or read-only Array, or a form |

```smalltalk refused
Smalltalk at: #Registry put: OrderedCollection new
"=> BoundaryViolation"
```

## Compiler leniencies

The ManyTalk compiler refuses what some classic compilers accept with a warning: a statement after
`^` ("statement after ^ is unreachable"), an undeclared variable, an assignment to an argument, and
every break of the assign-once rule outside a `#classic` package.

```smalltalk refused
^ 3.
4
"=> statement after ^ is unreachable"
```

## Errors and cleanup

| Classic | ManyTalk | Write instead |
|---|---|---|
| `[ … ] ifCurtailed: [ ^ nil ]`, `[ … ] ensure: [ ^ x ]` that swallow an error | where nobody in the process handles the error, the block runs, the `^` is not performed, and the process ends by the error; so it is for an error that leaves a transaction or the body of a task scope. Under a handler further out the `^` still decides the answer | `[ … ] on: Error do: [ :e \| e return: nil ]` |

```smalltalk refused
[ 1 / 0 ] ifCurtailed: [ ^ 5 ]
"=> ZeroDivide"
```

## Errors across processes

A failure inside a future, a task or an actor's turn does not hand the caller the original
exception object: it crosses as a description (class, message text, declared fields), rebuilt on
the caller's side as a fresh, non-resumable exception or delivered as that description. Code that
resumed, retried or inspected the payload of an exception from another process is rewritten: it
computes what it needs where the error happens, or it offers a restart there, which the waiting process or
an answer plan chooses (`manytalk:concurrency`, "Recovering from a child's error").

## Missing protocol: your own method or an extension

When converted code sends a selector the kernel lacks, search first: `implementors` and `senders`
find the kernel's own protocol under another name, `find_class` a class. Otherwise write the
method in your own class, or extend the kernel class. An extension may add a selector the kernel
class does not understand, filed under the category `*<YourPackage>` (it lands in
`<Class>.extension.st`); it may never override or edit a kernel method, and `save_method` refuses
that before effect:

```tonel
Extension { #name : #Collection }

{ #category : #'*Legacy-Shop' }
Collection >> sumOfAll [
	"The sum of the receiver's elements, 0 when it is empty."
	^ self inject: 0 into: [ :total :each | total + each ]
]
```

Prefer a name of your own over a classic name the kernel may define one day with other semantics.
