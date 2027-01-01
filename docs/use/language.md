# The language, beside standard Smalltalk

*Use. For whoever writes ManyTalk. Learn it first: [the eleven steps](../README.md#learn). Coming from another Smalltalk: the
[compatibility plan](compatibility-plan.md). Exact rules: the [specification](../../spec/foundation_specification.md).*

**If you don't know Smalltalk,** this is not the place to begin. The [first three steps](../learn/01-the-first-expression.md) have
what it takes for granted: how a message is written and which one goes first, classes and methods, blocks, lists and dictionaries.

**If you know Smalltalk,** ManyTalk reads as you are used to. These pages have what differs or is added:

| Page | What it holds |
|---|---|
| this one | [the differences in a table](#the-differences-at-a-glance), temporaries, messages that are not sent, weak references, errors and restarts |
| [Source text](language/source-text.md) | literals, arrays, blocks, what a name means, pragmas, what the compiler refuses, its limits |
| [Classes](language/classes.md) | the three branches, the class header in full, making, comparing and copying objects, changing a class |
| [Value classes](language/values.md) | objects that are their contents: declaring, making and comparing them |
| [Class-side state](language/class-side.md) | class variables and their forms, when `initialize` runs, globals |
| [Packages and files](language/packages.md) | the files of a project, a package's settings, adding methods to classes of others |

What the messages do is in [the library](library.md): [collections](library/collections.md), [numbers](library/numbers.md),
[text](library/text-and-streams.md), [futures](library/futures.md), [task scopes](library/task-scope.md),
[parallel collections](library/parallel-collections.md), [plans](library/plans.md), [transactions](library/transactions.md) and
[actors](library/actors.md). The class comments in the browser say the rest.

The examples run as they stand. What the workspace answers is behind `=>`; `…` stands for more text. A class or a method in an example is
there for the rest of its page. If `=>` stands behind one, ManyTalk refuses to save it, and says that.

## The differences at a glance

| In standard Smalltalk | In ManyTalk | More |
|---|---|---|
| `\| x \|` takes a new value as often as you like | it gets its value once; `\| var x \|` is the classic one | [Temporaries](#temporaries) |
| `Object subclass: #Account …` is a message | a class is its header, a text; its superclass is `IdentityObject`, `ValueObject` or a class below them | [Classes](language/classes.md) |
| an immutable object needs its own `=` and `hash` | a value class has them from its fields | [Value classes](language/values.md) |
| `#(1 2) = { 1. 2 }` is true | it is false: the literal is a value, and the braces make an `Array` | [Arrays](language/source-text.md#arrays) |
| a string can be changed, and two equal ones are two objects | a `String` is a value; a `StringBuilder` builds one | [Text](language/source-text.md#text) |
| any method may assign a class variable | it is a constant, unless a word in the header says otherwise | [Class-side state](language/class-side.md) |
| a global can be assigned | `Smalltalk at:put:` is the one way | [Globals](language/class-side.md#globals) |
| a changed class changes its objects | another instance variable, one less, another name or order reaches the objects that exist | [Changing a class](language/classes.md#changing-a-class) |
| an unknown name, or a statement after `^`, is a warning | it is an error, and nothing runs | [What the compiler refuses](language/source-text.md#what-the-compiler-refuses) |
| a class takes any method from any package | a class of the kernel takes only messages that it doesn't understand yet | [Extensions](language/packages.md#methods-for-a-class-of-another-package) |
| `fork`, `Semaphore`, `Delay` | futures, task scopes, transactions and actors | [the library](library/futures.md) |

## Temporaries

In standard Smalltalk the argument of a block is a name that keeps its value: nothing can be assigned to it. ManyTalk's temporaries
are such names, unless you say `var`.

| Declaration | Meaning | In standard Smalltalk |
|---|---|---|
| `\| x \|` | gets its value once, in one statement `x := …` of its own method or block, before it is read or used in a block | `[ :x \| … ] value: …` |
| `\| x := (…) \|` | gets it before the first statement: a literal, a variable, a block, or an expression in parentheses | the same |
| `\| var x \|` | a variable. Use it for sums, counters, and whatever a block assigns. It begins with `nil` | `\| x \|` |

```smalltalk
| squares := (#(1 2 3) collect: [ :n | n * n ])  var sum |
sum := 0.
squares do: [ :each | sum := sum + each ].
sum
"=> 14"
```

`var` belongs to the one name behind it: two variables are `| var a var b |`. If a temporary breaks its rule, the compiler says so
before anything runs, and names the remedy:

```smalltalk
| x |
x := 1.
x := x + 1.
x
"=> CompilationError: 3:1: `x` is assigned more than once …"
```

```smalltalk
| x |
#(1 2 3) do: [ :each | x := each ].
x
"=> CompilationError: 2:24: `x` is assigned inside a block …"
```

```smalltalk
| x |
^ (x := 3) + 1
"=> CompilationError: 2:3: `x` is assigned inside an expression …"
```

```smalltalk
| x show |
show := [ x printString ].
x := 3.
show value
"=> CompilationError: 2:11: a block references `x` before its assignment statement and would capture nil …"
```

```smalltalk
| x |
x printString
"=> CompilationError: 1:3: `x` is never assigned …"
```

Two branches that assign the same name become one statement: `x := ready ifTrue: [ 1 ] ifFalse: [ 2 ]`. Without the parentheses an
initial value ends at the first message, and a `var` takes none:

```smalltalk
| x := 3 + 4 |
x
"=> CompilationError: 1:10: '|' or a declaration expected after the initialiser …"
```

```smalltalk
| var x := 3 |
x
"=> CompilationError: 1:9: a 'var' cell takes no initialiser …"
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

A class variable is a constant, which the class-side `initialize` sets. For everything else a word before its name in the class header
says what kind of state it is: `once`, `local`, `dynamic` or `var`. [Class-side state](language/class-side.md) has each of them, and the
globals.

## Weak references

A register or a cache that must not keep its entries alive holds them in a `WeakArray`, a `WeakIdentitySet` or a
`WeakIdentityKeyDictionary`. An entry that something else still holds is never lost. One that nothing else holds may vanish at any
collection of garbage, without a word to anybody: if an object owns a file or a connection, close it yourself.

- Numbers, strings and other values are refused, for they have no end to wait for.
- It works in a process's or an actor's own state. In a constant, in a shared region, in something lent, or inside a transaction,
  every entry is kept.
- In a unit that you send to an actor, a weak reference can make all processes stand still for a moment. That happens if it leads to
  something that may not go along, by way of an object that others can hold too: a read-only copy, or the shared key of an
  `Ephemeron`. Then the runtime looks for everybody who holds that object. For a shared key it takes one to two tenths of a second
  with four million objects in shared storage, and for a copy much less. Take the weak reference out of the unit before the message,
  or use an ordinary one: then the unit is refused at once. `RuntimeDiagnostics transferStops` tells how long it was. A program
  that sends such a unit again and again, though it is refused each time, slows all others down.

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

`on:do:`, `ensure:`, `ifCurtailed:`, `return:`, `retry` and `resume:` are as in standard Smalltalk, and the library has
[the whole protocol](library/exceptions.md). `Error` can't be resumed; `Warning` and `Notification` can. In addition, code can offer named ways to go on, *restarts*, and a handler further out chooses one:

```smalltalk
[ #(1 0 4) collect: [ :each |
    [ 12 / each ] withRestart: #useValue do: [ :value | value ] ] ]
        on: ZeroDivide
        do: [ :e | e invokeRestart: #useValue with: 0 ]
"=> #(12 0 3)"
```

`e restarts` lists them, and `e hasRestart: #useValue` asks for one. Some errors offer one by themselves. `#resume` goes on with a value
in place of the failed message:

```smalltalk
[ 10 + (1 / 0) ] on: ZeroDivide do: [ :e | e invokeRestart: #resume with: 5 ]
"=> 15"
```

Such a restart serves only its own process. One that is declared with `withRestart:offering:do:` can also be chosen by the process that
made the child: [an example](../understand/programming-model/33-supervised-child.md).

**A `^` in a cleanup block doesn't take the place of a handler.** If nobody in the process handles the error, the cleanup block runs, its
`^` is not performed, and the process ends with the error:

```smalltalk
Class {
	#name : #Till,
	#superclass : #IdentityObject,
	#category : 'Shop'
}
```

```smalltalk method Till class
share: total among: people
	^ [ total / people ] ifCurtailed: [ ^ 0 ]
```

```smalltalk
[ Till share: 9 among: 0 ] on: ZeroDivide do: [ :e | e return: 1 ]
"=> 0"
```

```smalltalk
[ Till share: 9 among: 0 ] future value
"=> division by zero"
```

If the method is to answer 0 in any case, write `on: ZeroDivide do: [ :e | e return: 0 ]` in it.

What arrives when an error leaves its process or its transaction is a matter of
[the exception's class](language/classes.md#exceptions-that-cross).
