---
name: language
description: >-
  ManyTalk's language rules beside standard Smalltalk: every class under IdentityObject or
  ValueObject, never Object; assign-once temporaries, | x := expr | bindings and | var x | cells;
  what a block takes into another process; value classes (#kind : #value, #fields, factories over
  basicNew and complete, equality by content); sealed class-side state and its var, local,
  dynamic and once forms; package policies; header changes and new versions; the Tonel files of
  a project. Use when writing, reviewing or fixing ManyTalk classes and methods, and when the
  compiler or the image refuses a temporary, a class header, an = or hash method, or a store with
  ImmutableError or BoundaryViolation.
---

# The ManyTalk language, beside standard Smalltalk

ManyTalk reads Smalltalk-80 syntax and keeps the familiar class and method names. It adds a few
enforced rules so that work can run in parallel without data races. Every rule has a
standard-Smalltalk form; where ManyTalk offers a shorter form, the short form is a shortcut that
compiles to the standard one (a binding block, a constant holding a facility). Learn the rules
here. Make changes through the code tools (`manytalk:workflow`); the constructs that start work
in other processes are `manytalk:concurrency`; tests are `manytalk:testing`; bringing classic
Pharo, Squeak or VisualWorks code in is `manytalk:converting`.

The detail, with more examples:

- [references/temporaries.md](references/temporaries.md): every refusal of a temporary with its
  fix, the desugaring, loops and inlined blocks, what a block takes into another process. Read it
  when the compiler refuses a temporary or before writing a block another process runs.
- [references/classes.md](references/classes.md): value and identity classes in depth, the
  classifier's rules, new versions. Read it before defining a value class or changing a header.
- [references/class-side.md](references/class-side.md): sealing, what a constant may hold, the
  five forms of class-side bindings with runnable demonstrations. Read it before declaring a
  class variable.

## The differences at a glance

| Classic Smalltalk | ManyTalk | What to write |
|---|---|---|
| `Object subclass: #Foo …` | `Object` has its roots alone as direct subclasses | a subclass of `IdentityObject` or `ValueObject` (a TESSERA remote object's class: of `RemoteObject`) |
| `\| x \|` is a mutable cell | `\| x \|` is bound exactly once | `\| var x \|` for a cell, `\| x := (expr) \|` to bind at the start |
| a block shares its temporaries with any process | bindings cross by copy; a `var` cell only under a plan | bind the value first, or `futureUnder: #(x)` |
| `=` and `hash` methods on an immutable class | a value class: the runtime compares the declared fields | `#kind : #value` with `#fields`; no `=`, `hash` or `new` |
| `#(1 2) = { 1. 2 }`, `(x collect: […]) = #(1 2)` are true | false, without an error: `#( )` is a value, never equal to a mutable Array | `… = { 1. 2 }`, `… = #(1 2) asArray`, or `… asLiteralArray = #(1 2)` |
| class variables assignable anywhere, lazy `ifNil:` | constants, sealed after the class-side `initialize` | compute in `initialize`, or declare `var`, `local`, `dynamic`, `once` |
| `Smalltalk at: #Foo put: x`, assignable globals | every global is sealed | a constant, a `var` class variable, or a service (an actor) |
| redefining a class changes it in place | an instance variable added last reaches the instances that exist (it holds `nil`); any other layout change is a new version, and old instances keep the old class | `classify_class`, then `define_class`, with `newVersion` where it is one |

## 1. The roots: IdentityObject, ValueObject and RemoteObject

`Object` is abstract, and an application's class descends from one of two of its direct subclasses
(spec §1). The third, `RemoteObject`, is for TESSERA's remote objects alone (below):

- **`IdentityObject`**: objects with identity and, usually, state that changes: an account, a
  connection, a builder, a cache, a test fixture. `new` answers `self basicNew initialize`, as in
  Pharo; `=` is identity unless the class overrides `=` and `hash`, which an identity class may.
  Such a method decides between two identity objects alone: `=` with a value (a number, a String,
  `nil`) is false, whatever the class defines. `~=` negates `=`, and `==`, `~~`, `~=` and
  `identityHash` cannot be defined in any class.
  A class with only class-side methods that have effects (writing a file, mutating their
  arguments) is an identity class too.
- **`ValueObject` with `#kind : #value`**: immutable objects compared by content: an amount of
  money, a token, a parsed record, a point. A value has no identity: two equal values are
  interchangeable, and `==` compares their representations.
- **`ValueObject` with `#kind : #abstract`**: the abstract superclass of value classes, and a
  class with only class-side methods that compute without effects (an encoder, a parser façade).

Choose a value when the fields never change after construction and two objects with the same
contents should be equal; choose an identity object when anything about it changes or its identity
matters. Values cross process boundaries freely; an identity object belongs to the process or
actor that made it (`manytalk:concurrency`). `isValue` tells them apart.

`RemoteObject` is the root of the remote objects of TESSERA, an extension: objects that several machines
keep, each at one home and a *stand-in* anywhere else. Without that extension no class goes there.

```smalltalk run
Object subclasses
"=> #(IdentityObject RemoteObject ValueObject)"
```

**`#( )` is a value, `{ }` makes an Array.** An array literal is a `LiteralArray`: any two with the same
elements are `=` and `==`, nothing stores into one, and it crosses into every process. A brace
expression, and what `collect:`, `select:`, `,` or `asArray` answers, is a new mutable `Array`. The two
print alike and are **never equal**, and nothing signals when they are compared:

```smalltalk run
| doubled |
doubled := #(1 2) collect: [ :each | each * 2 ].
{ #(2 4) == #(2 4). doubled = #(2 4). doubled = { 2. 4 }. doubled asLiteralArray = #(2 4) }
"=> #(true false true true)"
```

So a test compares an Array with an Array: `self assert: #(2 4) asArray equals: doubled`. For a literal
of literals write `{ #(1 2) asArray. #(3 4) asArray }`. Ask `isArray` (true of both), not `isKindOf:
Array`.

A header naming `Object` as the superclass is refused everywhere: `manytalk build` reports
"`Basket` is a direct subclass of `Object`; §1 allows only `ValueObject`, `IdentityObject` and
`RemoteObject`",
`classify_class` answers `refused`, and `define_class` refuses before any effect. The doit below
takes the path `define_class` takes, only to show the message; in a project use the tool:

```smalltalk refused
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Basket, #superclass : #Object, #category : ''Sketch'' }'
    comment: 'A basket.')
"=> Object has exactly three direct subclasses, ValueObject, IdentityObject and RemoteObject"
```

## 2. Temporaries are bound once

| Declaration | Meaning | The standard Smalltalk it stands for |
|---|---|---|
| `\| x \|` | an assign-once binding: one statement `x := expr.` binds it | `[ :x \| rest ] value: expr` at that statement |
| `\| x := expr \|` | an initialised binding, bound before the first statement | `[ :x \| rest ] value: expr` |
| `\| var y \|` | a mutable cell: the classic temporary | the classic `\| y \|` |

The binding block is inlined: `^` and the other temporaries behave as in the method. The forms
mix in one bar, `| count := 0  var total  item |`, and `var` marks only the name after it: two
cells are `| var a var b |`. Method and block arguments are immutable, as in ANSI Smalltalk. The
rule for a plain `| x |`, in the method or block that declares it:

1. exactly one assignment, and it is a statement of its own (`x := expr.`): not inside a nested
   block (an `ifTrue:`, `do:` or `whileTrue:` block counts) and not inside an expression
   (`(x := e) foo`, `^ x := e`, `a := x := e`);
2. that statement comes before every read of `x` and before every block that mentions `x`;
3. it is assigned at all; otherwise declare it `var` (a `nil` cell) or initialise it.

The compiler refuses a violation before anything runs, and its message names the fix:

```smalltalk refused
| x |
x := 1.
x := x + 1.
x
"=> `x` is assigned more than once"
"=> declare `| var x |` if its value changes"
```

Accumulators, loop counters and anything a block assigns are cells:

```smalltalk run
| var sum |
sum := 0.
#(1 2 3 4) do: [ :each | sum := sum + each ].
sum
"=> 10"
```

A temporary declared inside a block is a fresh binding at each evaluation of the block, so it is
assign-once there even inside a loop: `1 to: 3 do: [ :i | | sq | sq := i * i. … ]` compiles.

The initialiser is a **primary**: a literal, a variable, a block, a brace array or a parenthesised
expression. Parenthesise a message:

```smalltalk run
| squares := (#(1 2 3) collect: [ :each | each * each ]) |
squares inject: 0 into: [ :total :each | total + each ]
"=> 14"
```

Without the parentheses `| n := self size |` declares `n := self` and a second temporary `size`,
which is never assigned; the message says so and shows `| x := (self size) |`.

The six refusals, by the start of their message:

| The message says | Fix |
|---|---|
| `x` is assigned more than once | `\| var x \|` |
| `x` is assigned inside a block | `\| var x \|` |
| `x` is assigned inside an expression | make the assignment a statement, or `\| var x \|` |
| `x` is read before its assignment statement | assign first, or `\| var x \|` |
| a block references `x` before its assignment statement | assign first, or `\| var x \|` |
| `x` is never assigned | assign it, `\| x := expr \|`, or `\| var x \|` for a `nil` cell |

Also refused: `| var x := 1 |` (a cell takes no initialiser: assign it in a statement) and a store
into an argument ("cannot store into argument x: it keeps its value"). A reflective store into a binding
(`thisContext tempAt:put:`) fails at run time.

## 3. What a block takes into another process

Inside one process blocks share temporaries as in any Smalltalk: two closures over one `var` cell
see the same cell. A block that runs in another process (a future, a task, a fork, a parallel
collection's callback) gets an environment of its own:

- a binding (`| x |`, `| x := e |`, an argument, `self`) is **copied in**: the reference, not the
  object. The object must itself be allowed to cross: a number, a String, a Symbol, a value, a
  read-only literal. A process-owned identity object, such as a fresh `OrderedCollection`, is
  refused with `BoundaryViolation`; so is `self` when it is an identity object.
- a `var` cell does not cross by default (`InvalidCapture`): bind its value to a temporary first,
  or name it in the operation's one `under:` plan to give the child a private snapshot.

```smalltalk run
| rate amount |
rate := 3.
amount := 7.
[ amount * rate ] future value
"=> 21"
```

```smalltalk refused
| var total |
total := 100.
[ total + 1 ] future value
"=> captures the var cell total without a snapshot"
```

```smalltalk run
| var total f |
total := 100.
f := [ total := total + 1. total ] futureUnder: #(total).
{ f value. total }
"=> #(101 100)"
```

The snapshot is the child's own cell: its store never reaches the parent's `total`. Every
operation that starts work elsewhere has a plain form and **one** form whose last keyword is
`under:` (`futureUnder:`, `Task execute:under:`, `asSafeCallableUnder:`, `Generator on:under:`,
`scope fork:under:`, `parallelCollect:under:`). Its argument is one plan: a `CapturePlan`, or an
array literal of Symbols as the snapshot shorthand; borrows and allocation requests compose with
`,`. An answer plan and supervision also have forms of their own (`futureAnswering:`, `fork:answering:`,
`futureSupervised`). Never make up a selector for another facet (`futureSnapshotting:` is the specification's
illustration; `manytalk lint --fix` rewrites it) and never name a binding in a plan (redundant: the lint reports
it). Which construct fits which job, borrows and leases: `manytalk:concurrency`.

## 4. Value classes

```tonel
"An amount of money in a currency, a value: two amounts of the same currency and number are
equal."
Class {
	#name : #Money,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #amount, #currency ],
	#constraints : { #amount : #number, #currency : #text },
	#category : 'Shop'
}

{ #category : #'instance creation' }
Money class >> amount: aNumber currency: aString [
	^ self basicNew setAmount: aNumber currency: aString; complete
]

{ #category : #initialization }
Money >> setAmount: aNumber currency: aString [
	amount := aNumber.
	currency := aString
]

{ #category : #accessing }
Money >> amount [
	^ amount
]

{ #category : #arithmetic }
Money >> + other [
	^ Money amount: amount + other amount currency: currency
]

{ #category : #printing }
Money >> printOn: aStream [
	aStream print: amount; space; nextPutAll: currency
]
```

- **The header** declares the representation: `#fields` in order, `#equalityKey` for the fields
  that compare (all of them by default), `#constraints` checked at completion (`#number`,
  `#integer`, `#text` for a String, `#value`, `#identity`). There are no `#instVars`.
- **Construction**: a class-side factory sends `basicNew`, sets the fields through an
  instance-side setter with ordinary assignments, and sends `complete`, which validates and
  freezes the value (`ValueConstructionError` when a constraint fails). There is no `new`
  (`shouldNotImplement`), and the setter fails with `ImmutableError` once the value is complete.
- **Equality** is the runtime's: same class declaration, equal key fields; an identity object in a
  field counts by its identity. `=` and `hash` are protected: a value class that defines one is
  refused before effect (`ProtectedSemanticsError`). Accessors, arithmetic,
  `printOn:` and other comparisons (`<`, `closeTo:`) are ordinary methods.
- Every class declaration is an equality domain of its own: values of two declarations never
  compare equal, whatever their fields, and that includes a new version of the same class.

```smalltalk run
{ (1 -> 2) = (1 -> 2). (1 -> 2) == (1 -> 2). (1 -> 2) isValue }
"=> #(true true true)"
```

```smalltalk refused
(1 -> 2) setKey: 3 value: 4
"=> ImmutableError"
```

## 5. Class-side state is sealed

A class variable (`#classVars`) or class-side instance variable (`#classInstVars`) is a
**constant** by default: the class-side `initialize` binds it, then it is sealed, and any later
store, a reflective one included, fails with `ImmutableError`. The kernel's classes run their
`initialize` in the kernel's boot; an application's classes in the build's load step, in ordinary
processes after the kernel's boot, in the packages' order, superclasses first. So there is no lazy
initialisation (`^ Default ifNil: [ Default := self new ]` fails at its store), and a constant
holds only data every process may share: numbers, Strings, Symbols, values, classes, literal
Arrays, an Array of such made read-only with `asReadOnlyCopy`. A fresh identity object
(`OrderedCollection new`, `self new` of an identity class) fails the build with
`BoundaryViolation`. Every global is sealed as well: an assignment to one fails, and only a change
of code rebinds a name.

Anything else is one of four other forms, declared by a word before the name in the header:

| Header entry | Form | How methods use the plain name | Use for |
|---|---|---|---|
| `'Limit'` | constant | read; a store fails | defaults, tables, configuration |
| `'once Default := [ … ]'` | write-once | the first read runs the rule in the reading process; a later store fails | a shareable value computed lazily |
| `'once Settings'` | write-once, no rule | the program makes the first store; a read before it signals `UnboundBinding` | a value whose computation has an effect |
| `'var Hits'` | shared cell | each read and store is one shared access | a counter or flag with a named writer |
| `'local Cache := [ Dictionary new ]'` | process-local | each process reads and stores its own value | per-process caches and settings |
| `'dynamic Mode := #normal'` | dynamic | `Mode value: x during: [ … ]` binds it; a store is a compile error | context for the work a process starts |

Each form is, in standard Smalltalk, a constant holding a facility, used through `value` and
`value:`: `'once'` is `WriteOnce rule: [ … ]`, `'local'` is `ProcessLocal fresh: [ … ]` (or
`ProcessLocal default: x` with a literal rule, `nil` without one), `'dynamic'` is
`DynamicBinding default: x`. The shortcut compiles a read of the plain name to `value` and a store
to `value:`, the same code. In an application **declare the form in the header**: the build makes
the facility before the class-side `initialize` runs; building one by hand in `initialize` is
refused, the facility being a fresh object of an ordinary process. A `once` rule answers shareable
data, such as a value from a factory; an identity object fails at the first read
(`BoundaryViolation`); it has no external effect (`TransactionEffectError`: no file, clock, send or
`future`), so such a value is stored by ordinary code instead. A `var` cell takes shareable values only, and a compound update such as
`Hits := Hits + 1` is atomic only inside `Transaction atomic:`. Name the writers of a `var` in the
class comment. State with several writers or with effects belongs to an actor reached through a
constant (`manytalk:concurrency`). A class with every form, the demonstrations and how to choose:
[references/class-side.md](references/class-side.md).

## 6. Package policies

`package.st` may set two policies, both `#immutable` by default:

```text
Package {
	#name : #'Legacy-Shop',
	#requires : [ #'Kernel-Objects', #'Kernel-Collections' ],
	#temporaries : #classic,
	#classVariables : #classic
}
```

`#temporaries : #classic` compiles every plain temporary of the package as a classic cell;
`#classVariables : #classic` leaves every class-side variable of the package a `var` cell, never
sealed. They exist for unconverted classic code, as a step before `manytalk convert`
(`manytalk:converting`); new code keeps the defaults. Doits (`evaluate`, `manytalk run --eval`)
always compile under `#immutable`, and a package defined by `define_package` has the defaults.

## 7. Changing a class: the classifier and new versions

Before changing a header, ask `classify_class` (a dry run) what the change is:

- `noChange`; `ordinary`: the comment, the category, class variables added with their forms. Then
  `define_class` applies it in place and keeps the class, its instances and its methods.
- `layoutChanging`: other instance variables, added, left out, renamed or in another order, and nothing else beside
  what is ordinary. `define_class` applies it in place, **to the class and to every instance that
  exists**, those of its subclasses included. A new variable holds `nil` there, the values of the
  others and the identity stay, and no method of an instance runs (no `initialize`). Header and
  `methods` take effect together or not at all, in one stop of the image as long as a collection of
  its whole memory. Code that reads a new variable has to expect `nil` in old instances, or fill them
  in an `evaluate`.
  - **Left out**, a variable is gone with its values. `changes.removed` says how many objects have one:
    if any does, **tell the user** ("412 objects have a value in `limit`. Remove it, and the values are
    gone."), and send the number: `removed: { "limit": 412 }`. Without it `define_class` is refused; with it a
    dialog asks the user, also where the class is yours, and only their yes lets the values go. `changes.users` are the methods to
    correct: send them in `methods`, one of a class below with its `class`. The refusal without them has
    the source and the `base` of each.
  - **Renamed:** where one goes and another comes, `changes.open` is true and the kind is `refused` until
    `renamed` says whether they are one: `{ "ceiling": "limit" }`, and the values stay and the new name
    comes into the methods by itself, or `{}`. Ask the user if you don't know.
  - Tell the user what the answer's `report` says.
- `descriptorChanging`: the superclass, the kind, the type,
  a value's fields, key or constraints, a class variable removed or its form or rule changed, any
  change of the class-side instance variables, the variables of a class with an escape schema.
  `define_class` refuses it unless `newVersion` is true;
  `reason` says what to write instead, where that helps.
- `refused`: a rename (define the new class, remove the old), `Object` as the superclass, a class
  of the kernel's packages beyond its comment and category.

A **new version** is a fresh class under the same name: every method of the old class is
recompiled from its source against the new header (all of them must compile, or nothing
changes), its class-side `initialize` runs afresh, and the name is rebound. The old class stays,
retired (`list_classes` marks it), with its instances, which keep their class and layout; nothing
is migrated. Don't ask for one where `layoutChanging` does: it would cut the old instances off. A value class's new version is a new equality domain, so its values never equal the
old ones. A class with subclasses gets no new version (the refusal names them). Details:
[references/classes.md](references/classes.md).

## 8. The files of a project

```text
project.st                        Project { #name : 'Shop', #sources : 'src' }
src/Shop/package.st               its comment, then Package { #name : #Shop, #requires : [ … ] }
src/Shop/Money.class.st           one class: its comment, its header, its methods
src/Shop/Integer.extension.st     the package's methods of a kernel class
src/Shop-Tests/…                  the tests (#requires : [ #Shop, #SUnit ])
```

- A class file is the class comment in double quotes (`""` for a quote inside), the header
  `Class { … }`, then each method as `{ #category : #accessing }` followed by `Money >> amount [
  … ]` or `Money class >> amount: aNumber currency: aString [ … ]`.
- `#requires` is the load order (superclasses' packages first); a kernel package is named as the
  kernel names it (`#'Kernel-Objects'`, `#'Kernel-Collections'`, `#SUnit`). Methods refer to each
  other late, so only class definitions need the order.
- An **extension** adds methods to a class of another package. On a kernel class, it adds only a
  selector the class does not understand, not even by inheritance. Every method in an extension
  file of a class of another package is filed under `*<YourPackage>` or
  `*<YourPackage>-<protocol>`, never under a plain protocol: the build refuses it. An application never overrides or edits a kernel method or class, and the
  tools refuse it before effect.
- Every class has a class comment and every package a package comment (`manytalk lint` reports a
  missing one).

```tonel
Extension { #name : #Integer }

{ #category : #'*Shop' }
Integer >> isCube [
	"Whether the receiver is the cube of an integer: 27 isCube, 9 isCube not."
	| var root |
	root := 0.
	[ root * root * root < self abs ] whileTrue: [ root := root + 1 ].
	^ root * root * root = self abs
]
```
