# Reflection

*Library reference. The class header, sending by name, and changing a class: [Classes](../language/classes.md).
Exact rules: [specification §28](../../../spec/foundation_specification.md).*

What a program can ask about objects, classes, methods and the code that is running, and what it can't change.

```smalltalk
{ 3 class. 3 isKindOf: Number. 3 respondsTo: #factorial. Integer canUnderstand: #factorial }
"=> #(SmallInteger true true true)"
```

## Asking an object

| Message | Answers |
|---|---|
| `class` | its class |
| `isKindOf: Number`, `isMemberOf: SmallInteger` | whether its class is this one or below it; whether it is exactly this one |
| `isNumber`, `isString`, `isSymbol`, `isArray`, `isBlock`, `isNil`, `isCollection`, `isClass` | the usual questions, which every object answers |
| `respondsTo: #size` | whether it understands the message |
| `isValue` | whether it is a [value](../language/values.md) |
| `isReadOnly` | whether nothing can be stored into it: a value, or what `asReadOnlyCopy` answers |
| `instVarNamed: 'name'`, `instVarAt: 1` | what is in an instance variable |
| `instVarNamed: 'name' put: 3`, `instVarAt: 1 put: 3` | stores there |

`instVarNamed:put:` goes around the methods of the class, and may leave an object in a state that they don't expect. It is for tools. It doesn't go around
the rest: a value stays as it is (`ImmutableError`), an object of another process stays closed (`OwnershipError`), and so does what stands for
something that the runtime does, a future for example (`ProtectedObjectError`, [below](#what-is-protected-and-why)).

```smalltalk
| pair |
pair := 1 -> 2.
pair instVarNamed: 'value' put: 3
"=> ImmutableError: write to a completed value or read-only object"
```

## Asking a class

| Message | Answers |
|---|---|
| `name`, `category`, `comment`, `package` | |
| `superclass`, `allSuperclasses`, `subclasses`, `allSubclasses`, `inheritsFrom: Collection` | |
| `instVarNames`, `allInstVarNames`, `classVarNames` | names, its own or with those of its superclasses |
| `selectors`, `allSelectors`, `includesSelector: #add:` | the messages that it has methods for itself; those of its superclasses too |
| `canUnderstand: #add:`, `whichClassIncludesSelector: #add:` | whether its objects understand a message, and where the method stands |
| `protocols`, `selectorsInProtocol: 'adding'` | |
| `isAbstract`, `isValueClass` | |

```smalltalk
{ OrderedCollection superclass. OrderedCollection includesSelector: #isEmpty. OrderedCollection whichClassIncludesSelector: #isEmpty }
"=> #(SequenceableCollection false Collection)"
```

`=`, `==`, `hash` and their kin belong to the runtime for many classes. Then `canUnderstand:` says yes, and no class includes them:
[comparing](../language/classes.md#comparing).

The image itself answers what there is:

| Message | Answers |
|---|---|
| `Smalltalk allClasses`, `Smalltalk classNamed: #Account` | |
| `Smalltalk at: #Account`, `… ifAbsent: [ … ]`, `Smalltalk includesKey: #Account` | a [global](../language/class-side.md#globals) |
| `Smalltalk packages`, `Smalltalk packageNamed: #Shop` | |
| `PackageManager implementorsOf: #add:`, `PackageManager sendersOf: #add:` | `{ class name. #instance or #class }` for each, and for the senders the selector too |

The image that you install holds the kernel's own tests too, so `allSubclasses` names a few classes that are made for them.

## Methods

`Integer >> #factorial`, or `Integer compiledMethodAt: #factorial`, answers a method:

| Message | Answers |
|---|---|
| `selector`, `methodClass`, `category`, `numArgs` | |
| `sourceCode` | the text. `Integer sourceCodeAt: #factorial` is shorter |
| `pragmas`, `hasPragma: #runsAlone`, `pragmaAt: #runsAlone` | [pragmas](../language/source-text.md#pragmas) |
| `literals` | the literals in it, and the messages that it sends |
| `disassembly` | the instructions that it was compiled to |

```smalltalk
{ (Collection >> #isEmpty) methodClass. (Collection >> #add:) numArgs. (Integer sourceCodeAt: #isInteger) lines first trimmed }
"=> #(Collection 1 'isInteger')"
```

If the class has no such method itself, the error is `KeyNotFound`, even if it inherits one. `lookupSelector:` searches the superclasses too, and answers
`nil` if there is none.

## Code that is running

`thisContext` is the run of a method or a block that is going on here, and `signalerContext` of an [exception](exceptions.md) the one that has
signalled it:

| Message | Answers | When the run has ended |
|---|---|---|
| `selector`, `method`, `isBlockContext`, `process`, `printString` | which method, and whether it is a block in it; whose run it is | the same |
| `isLive` | `true` | `false` |
| `sender` | the one that has called it, `nil` at the end | `InvalidContextOperation` |
| `receiver`, `variableNamed: #total` | the receiver; what the variable holds now | `InvalidContextOperation` |
| `variableNames` | the names of its arguments and temporaries | the same |
| `sourceText`, `sourceRange` | the expression that it evaluates, as it is written; the place of these characters in the method's `sourceCode` | the whole method or block |
| `home` | the run of the method in which the block stands; in a child process a `HomeDescriptor`, which only tells the method | `InvalidContextOperation` |

So keep what you need of a context, and not the context: when its method or block has returned, it shows nothing any more, and keeps nothing in memory.

```smalltalk
| block kept |
block := [ :x | thisContext ].
kept := block value: 7.
{ kept isLive. kept isBlockContext. [ kept variableNamed: #x ] on: Error do: [ :error | error class ] }
"=> #(false true InvalidContextOperation)"
```

Another process that meets a context learns which run it is, its whole method or block for `sourceText`, and for everything else gets an `OwnershipError`.

```smalltalk
[ 3 + (#(1 2) at: 5) ] on: Error do: [ :error |
    | var context |
    context := error signalerContext.
    [ context sourceText includesSubstring: '5' ] whileFalse: [ context := context sender ].
    { context sourceText. context sourceRange } ]
"=> #('(#(1 2) at: 5)' (7 to: 20))"
```

The method is compiled again for each such answer, which takes a few milliseconds, and longer for a long method. Where that doesn't give the code that runs, the answer is `nil` and no
wrong place: for a method without a source, or one that another version of ManyTalk has compiled.

The block of `ifTrue: [ … ]`, `to: 9 do: [ … ]` and the like is a part of its method and has no context of its own. `[ thisContext ] value` has.

A block tells its variables too, those that it uses of the scopes around it, to the process that has made it:

```smalltalk
| total tax |
total := 40.
tax := [ :rate | total * rate ].
{ tax variableNames. tax variableNamed: #total }
"=> #(#(#total) 40)"
```

So a handler can write a log of where an error was:

```smalltalk
[ #(1 2) at: 5 ] on: Error do: [ :error |
    | names var context |
    names := OrderedCollection new.
    context := error signalerContext.
    [ context isNil or: [ names size = 3 ] ] whileFalse: [
        names add: context printString.
        context := context sender ].
    names last ]
"=> 'LiteralArray>>at:'"
```

A context is a view, and no way to move the program. `tempAt:put:`, `return:`, `restart` and `terminate` signal `InvalidContextOperation`, and so does
a copy: nothing in it changes a variable or what `sender` is, or goes back to a method that has ended. Use `^`, exceptions and
[restarts](exceptions.md#restarts).

`Processor activeProcess` is the process that is running. It has a `name`, which it can set itself with `name: 'import'`, and a `priority`.

## Running a text

`Compiler evaluate: '3 + 4'` compiles a text as the workspace does, and runs it in the process that asks. `evaluate: aText for: anObject` makes
`self` mean this object.

```smalltalk
{ Compiler evaluate: '3 + 4'. Compiler evaluate: 'self size' for: 'pen' }
"=> #(7 3)"
```

```smalltalk
Compiler evaluate: '3 +'
"=> CompilationError: 1:4: expression expected, found end of input"
```

It may do whatever your program may do. Never give it a text that comes from outside.

Classes and methods are changed by `PackageManager`, in the browser and in the tools. A program rarely has a reason to.

## What is protected, and why

Several processes use the same classes, and the runtime relies on them. So not everything that an object is made of can be reached:

| You can't | Because |
|---|---|
| change a method, a class or its method dictionary by a message to the class | the others would run half of a change. `PackageManager` makes each change whole, and in order |
| give an object another class, or exchange two objects with `become:` | a loan, a value's equality and compiled code count on it |
| make a `Process`, a `Future` or an `OwnedRegion` with `basicNew`, or store into one | they stand for something that the runtime does, and what you made would stand for nothing |
| copy one, or a block, a class or a loan | the same. Hand on the object itself: everybody may ask a future for its `value` |
| read an object that belongs to another process | [ownership](plans.md) holds for tools too |

```smalltalk
Future basicNew
"=> ProtectedObjectError: no instance of Future is made but by the runtime or a creation operation of the class"
```

`basicIsProtected` tells whether an object is one of those. A `deepCopy` of something that holds such an object keeps it:

```smalltalk
| order copy |
order := Array with: [ 3 ] future with: (Array with: 1).
copy := order deepCopy.
{ (copy at: 1) == (order at: 1). (copy at: 2) == (order at: 2). (order at: 1) basicIsProtected }
"=> #(true false true)"
```

Not there at all: `allInstances`, for the objects of other processes are none of your business, `halt` and `inspect` in code (the browser's **Inspect it** opens
an object), finalizers (`whenUnreachableDo:` signals `CapabilityUnavailable`), and a way to go back to an earlier context. Somebody who holds objects without keeping them alive takes
[weak references](../language.md#weak-references).
