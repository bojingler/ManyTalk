# The language, beside standard Smalltalk

*Use. For whoever writes ManyTalk. Learn it first: [the eleven steps](../README.md#learn). Coming from another Smalltalk: the
[compatibility plan](compatibility-plan.md). Exact rules: the [specification](../../spec/foundation_specification.md).*

*This page is a beginning: what isn't here may exist all the same. Not covered yet: value classes, the class header in full,
packages and their settings, new versions of a class, array literals.*

**If you don't know Smalltalk,** this page is not the place to begin. The
[first three steps](../learn/01-the-first-expression.md) have what it takes for granted: how a message is written and which one
goes first, classes and methods, blocks, lists and dictionaries. From there you can read on here.

**If you know Smalltalk,** ManyTalk reads as you are used to. This page has what differs: temporaries, class-side state, weak
references, and errors that let a program go on. What crosses into another process is on the pages of the [library](library/plans.md).

## Temporaries

| Declaration | Meaning |
|---|---|
| `\| x \|` | gets its value once, in one statement `x := …` of its own method or block, before it is read or used in a block |
| `\| x := (…) \|` | gets it before the first statement: a literal, a variable, a block, or an expression in parentheses |
| `\| var x \|` | a variable as in classic Smalltalk. Use it for sums, counters, and whatever a block assigns |

```smalltalk
| squares := (#(1 2 3) collect: [ :n | n * n ])  var sum |
sum := 0.
squares do: [ :each | sum := sum + each ].
sum
"=> 14"
```

If a temporary breaks its rule, the compiler says so before anything runs, and names the remedy:

```smalltalk
| x |
x := 1.
x := x + 1.
x
"=> CompilationError: 3:1: `x` is assigned more than once …"
```

The first two kinds go along into other processes. A `var` only does so as a copy, which a [plan](library/plans.md#copies-of-temporaries)
names. `manytalk convert <dir> --in-place` adds the declarations to classic code.

Each round of a loop has temporaries of its own, and they are `nil` when it begins. That holds for a `var` too, and for every kind of loop.
You see it when a block outlives its round:

```smalltalk
| kept |
kept := OrderedCollection new.
1 to: 3 do: [ :i | | var last | last := i * 10. kept add: [ last ] ].
(kept collect: [ :each | each value ]) asArray
"=> #(10 20 30)"
```

If all rounds are to share a variable, declare it before the loop.

## Messages that the compiler carries out

Some messages are never sent when their blocks stand right there in the code. The compiler makes a test or a loop of them, as other
Smalltalks do:

- `ifTrue:`, `ifFalse:` and both together, `and:`, `or:`, `ifNil:`, `ifNotNil:` and both together
- `whileTrue:`, `whileFalse:`, `whileTrue`, `whileFalse`, `repeat`
- `to:do:`, and `to:by:do:` if the step is a number in the code, such as `2` or `-1`
- `value` and its kin, sent to a block in the code: `[ :x | … ] value: 3`

For your own classes this means: **a method of yours with such a name isn't asked there.** A loop asks its start for `<=` instead (for `>=`,
if the step is negative) and for `+`:

```smalltalk
[ nil to: 7 by: 2 do: [ :day | day ] ]
    on: MessageNotUnderstood
    do: [ :e | e message selector ]
"=> #'<='"
```

If your class is to have its own way to loop, give the method another name. Or put the block into a variable: then the message is always sent.

## Class-side state

A class variable is a constant. The class-side `initialize` sets it, and afterwards every assignment fails with
`ImmutableError`, so there is no lazy initialisation with `ifNil:`. The same goes for class-side instance variables and for
globals; `Smalltalk at: #Name put: value` is the one way to give a global another value.

A constant holds what every process may share: numbers, strings, symbols, values, classes. For everything else a word before the
name, in the class header, says what kind of state it is:

| In the header | Means | In methods | Without the short form |
|---|---|---|---|
| `'Limit'` | a constant | `Limit` | |
| `'once Version := [ … ]'` | computed at the first reading, then fixed | `Version` | `Version := WriteOnce rule: [ … ] asSafeCallable`, read with `Version value` |
| `'once Settings'` | set once by the program | `Settings := aValue` | `Settings := WriteOnce new` |
| `'local Cache := [ Dictionary new ]'` | one for each process | `Cache at: #answer put: 42` | `Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable` |
| `'dynamic Current := nil'` | given to the processes that a block starts | `Current value: x during: [ … ]` | `Current := DynamicBinding default: nil` |
| `'var Hits'` | one variable for all processes | `Hits := Hits + 1` | the classic class variable |

- **`once` with a block:** the first reader computes it. The block must answer something that can be shared, and may do only what
  a transaction may do: no file, no clock, no new process (`TransactionEffectError`), for two processes may compute it at the same
  time. For that reason `[ self new ]` suits no class with the inherited `new`; a value's own factory does.
- **`once` without a block:** the program sets it where it starts. Reading it earlier signals `UnboundBinding`;
  `self classVarIsBound: 'Settings'` asks first.
- **`local`:** every process that reads it first gets a value of its own. Without a block it begins with `nil`. Its block is ordinary
  code and may do anything, outside a transaction.
- **`dynamic`:** `Current value: x during: [ … ]` holds for the block and for the children that it starts. An assignment is an error
  of compilation.
- **`var`:** takes only what can be shared. `Hits := Hits + 1` reads and writes, so it belongs into `Transaction atomic:`. Say in the
  class comment who writes it.
- A block of `once` or `local` that reads its own variable signals `RecursiveInitialization`.

In an application, and for a class made in the browser, use the short form. The long one works only in the kernel's own sources,
whose `initialize` runs while the image is built; elsewhere it fails with `BoundaryViolation`.

State that many processes change, or that has effects, belongs to an [actor](library/actors.md) that a constant names. A cache that
several processes fill is a `SharedCache`. `manytalk inspect corpus` lists the kinds that a source tree declares, and `manytalk
convert` marks the variables that classic code assigns outside `initialize`.

## Weak references

A register or a cache that must not keep its entries alive holds them in a `WeakArray`, a `WeakIdentitySet` or a
`WeakIdentityKeyDictionary`. An entry that something else still holds is never lost. One that nothing else holds may vanish at any
collection of garbage, without a word to anybody: if an object owns a file or a connection, close it yourself.

- Numbers, strings and other values are refused, for they have no end to wait for.
- It works in a process's or an actor's own state. In a constant, in a shared region, in something lent, or inside a transaction,
  every entry is kept.

`ExampleForgettingRegistry` in `corpus/` forgets the open documents that nobody holds:

```smalltalk
| registry report before |
registry := ExampleOpenDocuments new.
report := registry open: 'report'.
registry open: 'scratch'.
before := registry titles.
RuntimeDiagnostics collectGarbage.
{ before. registry titles }
"=> #(#('report' 'scratch') #('report'))"
```

## Walking a set

A `Set`, a `Dictionary` or a `Bag` promises no order. If a block removes *other* elements from the collection that it is walking, it may
miss some of those that stay, and meet some twice. Walk a copy, or collect first and remove afterwards.

## Errors and restarts

`on:do:`, `ensure:`, `ifCurtailed:`, `return:`, `retry` and `resume:` are as in standard Smalltalk. In addition, code can offer named
ways to go on, *restarts*, and a handler further out chooses one:

```smalltalk
[ #(1 0 4) collect: [ :each |
    [ 12 / each ] withRestart: #useValue do: [ :value | value ] ] ]
        on: ZeroDivide
        do: [ :e | e invokeRestart: #useValue with: 0 ]
"=> #(12 0 3)"
```

`e restarts` lists them, and `e hasRestart: #useValue` asks for one. Such a restart serves only its own process. One that is
declared with `withRestart:offering:do:` can also be chosen by the process that made the child:
[an example](../understand/programming-model/33-supervised-child.md).
