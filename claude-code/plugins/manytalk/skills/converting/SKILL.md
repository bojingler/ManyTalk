---
name: converting
description: >-
  Bringing classic Smalltalk (Pharo, Squeak, VisualWorks) code into a ManyTalk application
  project: the Tonel layout under src/, the package policies #temporaries : #classic and
  #classVariables : #classic as the first step, manytalk convert and its options, Object
  subclasses moved to IdentityObject or ValueObject, class variables and lazy initialisation
  turned into sealed constants and the var, local, dynamic and once forms, the classic behaviour
  the kernel lacks, and manytalk lint. Use when porting or importing existing Smalltalk sources,
  or when classic code fails to build or run in ManyTalk.
---

# Converting classic Smalltalk to ManyTalk

ManyTalk keeps Smalltalk's syntax and the well-known class names, but some semantics differ on
purpose: temporaries are bound once, class-side state is sealed, no class goes directly below `Object`, and
the kernel is a library of its own, not a port of a classic one. Converting a package is mostly
mechanical: lay it out as a project, get it compiling under the classic policies, let
`manytalk convert` mark what must stay mutable, fix by hand what no tool can see, and prove the
result with `manytalk build`, `lint` and `test`. The rules themselves are `manytalk:language`; the
tool loop in a live image is `manytalk:workflow`; classic process code (`fork`, `Semaphore`) is
rewritten with `manytalk:concurrency`; tests are `manytalk:testing`.

- [references/convert-and-lint.md](references/convert-and-lint.md): every option of
  `manytalk convert` and `manytalk lint`, their output, the reasons for each `var` marker, the
  checks and what `--fix` rewrites. Read it when running either command.
- [references/classic-differences.md](references/classic-differences.md): the classic behaviour
  the kernel lacks or changes, with the ManyTalk form of each. Read it when converted code fails
  at run time (`MessageNotUnderstood`, `ImmutableError`, `BoundaryViolation`, an undeclared
  `Semaphore`).

## What changes, and who changes it

| Classic code | ManyTalk | Done by |
|---|---|---|
| `#superclass : #Object` | `#IdentityObject`, or `#ValueObject` with `#kind : #value` or `#abstract` | you; the build refuses `Object` |
| a temporary reassigned, assigned in a block, never assigned | `\| var x \|` | `manytalk convert` |
| a class variable assigned outside the class-side `initialize` | `'var Count'` in the header | `manytalk convert` |
| lazy initialisation, mutable defaults, caches, registries in class variables | a constant, `once`, `local`, `dynamic`, or an actor | you |
| a class-side `initialize` that stores a fresh collection | shareable data, or a form | you; the build refuses it |
| an immutable class with `=` and `hash` | a value class | you (optional, see step 5) |
| strings built in place, array literals mutated or compared with an Array, in-place `sort:`, `Semaphore` | the kernel's forms | you |
| `futureSnapshotting:` and other plan selectors, redundant snapshot names | one `under:` plan | `manytalk lint --fix` |

Nothing re-creates classic behaviour for you: a compatibility parcel with classic protocols is
planned, not part of this release. Convert the code to the ManyTalk forms.

## The procedure

### 1. Lay the code out as a project

```text
project.st                         Project { #name : 'Shop', #sources : 'src' }
src/Legacy-Shop/package.st         a comment, then Package { #name : #'Legacy-Shop', … }
src/Legacy-Shop/Basket.class.st    one class per file
src/Legacy-Shop/Integer.extension.st
src/Legacy-Shop-Tests/…            the tests, requiring #'Legacy-Shop' and #SUnit
```

ManyTalk reads Tonel only. Pharo's Tonel export reads as it is (its `#package` and `#tag` keys,
symbol categories and multi-line arrays are accepted); code from another dialect is exported or
rewritten into Tonel first. `#requires` lists the packages whose classes must load first, the
kernel's by their names (`#'Kernel-Objects'`, `#'Kernel-Collections'`, `#SUnit`). Give every class
and package a comment: `manytalk lint` reports a missing one.

### 2. Make it compile under the classic policies

Add both policies to each `package.st`, so that classic temporaries and class variables keep their
classic meaning for now:

```text
Package {
	#name : #'Legacy-Shop',
	#requires : [ #'Kernel-Objects', #'Kernel-Collections' ],
	#temporaries : #classic,
	#classVariables : #classic
}
```

Then fix what the policies do not cover, until `manytalk build --project .` writes an image:

- every `#superclass : #Object`: `IdentityObject` for anything with state (the safe default),
  `ValueObject` with `#kind : #abstract` for a class-side-only helper that computes. The build
  says: "`Basket` is a direct subclass of `Object`; §1 allows only `ValueObject`, `IdentityObject`
  and `RemoteObject`"; the last is for TESSERA's remote objects.
- what the compiler refuses outright: a statement after `^`, an undeclared global such as
  `Semaphore`, `Delay`, `Date`, `Time` or `Random`, which the kernel does not define
  ([references/classic-differences.md](references/classic-differences.md)).
- a class-side `initialize` that stores a fresh identity object (`Registry := OrderedCollection
  new`) fails the build's load step with `BoundaryViolation`: see step 4.

Under `#classic`, every plain temporary is a classic cell:

```smalltalk refused
| sum |
sum := 0.
#(1 2 3) do: [ :each | sum := sum + each ].
sum
"=> `sum` is assigned inside a block"
```

A doit always compiles under the default policy, as above; the same method in a `#classic`
package compiles, and after conversion reads:

```smalltalk run
| var sum |
sum := 0.
#(1 2 3) do: [ :each | sum := sum + each ].
sum
"=> 6"
```

### 3. Convert

`manytalk convert` takes the sources root or one package directory (not the project directory)
and changes only declarations: it marks `var` on each temporary that breaks the assign-once rule
and on each class-side variable that a method assigns outside a class-side `initialize`.
Commit first, so that `git diff` shows exactly what it did, then:

```sh
manytalk convert src --verbose      # a dry run: every marker with its reason, nothing written
manytalk convert src --in-place     # rewrite the changed files
git diff                            # review: only `var` markers
```

`--out <dir>` writes a converted copy instead; `--initialised` also folds a first assignment
statement into `| x := (e) |`; `--to-classic` is the inverse, for exporting back. Converting
converted code changes nothing. The converter never edits `package.st`; it notes a `#classic`
package ("the converted sources also compile under #immutable — remove the key to adopt the
default"). **Remove both policy keys** and build again. Options and output:
[references/convert-and-lint.md](references/convert-and-lint.md).

### 4. Class-side state, by hand

After conversion every class variable is either a constant (bound in the class-side `initialize`,
sealed after it) or `var` (assigned elsewhere). The converter keeps classic behaviour where it
can; a `var` is often not what the code means, and some classic idioms fail at run time:

| Classic idiom | Why change it | ManyTalk form |
|---|---|---|
| `TaxRate := 20` in the class-side `initialize`, only read elsewhere | — | a constant: nothing to do |
| `Count := Count + 1` in a method | — | `'var Count'` (the converter's mark); name the writer in the class comment; atomic only inside `Transaction atomic:` |
| `^ Default ifNil: [ Default := self zero ]`, when the default is a value | the converted `var` works, but stays writable; `once` fixes the value at the first store | `'once Default := [ self zero ]'`, the method `^ Default` |
| `^ Default ifNil: [ Default := self new ]`, an identity class | a `var` holds only shareable data (`BoundaryViolation`) | `'local Default := [ self new ]'`: one per process; or an actor if processes must share it |
| `Cache ifNil: [ Cache := Dictionary new ]` | the same | `'local Cache := [ Dictionary new ]'`, one per process |
| `Current := x` around some work, restored after | a `var` is one cell for every process, not per extent | `'dynamic Current := nil'` and `Current value: x during: [ … ]` |
| a registry many methods add to | a mutable object in a class variable | an actor owning it (`manytalk:concurrency`) |
| `Registry := OrderedCollection new` in `initialize` | a fresh identity object (`BoundaryViolation` at load) | a literal or `asReadOnlyCopy` Array for a table; otherwise a form above |

The form goes in the header; the methods keep using the plain name (`^ Default`, `Cache at: key`),
which compiles to the facility's `value` and `value:`. Do not build the facility by hand in
`initialize`: in an application that is refused. Details: `manytalk:language`, section 5.

Before and after, the whole class:

```tonel
"A basket of priced items."
Class {
	#name : #Basket,
	#superclass : #Object,
	#instVars : [ 'items' ],
	#classVars : [ 'Default', 'TaxRate', 'Created' ],
	#category : 'Legacy-Shop'
}

{ #category : #'class initialization' }
Basket class >> initialize [
	TaxRate := 20.
	Created := 0
]

{ #category : #'instance creation' }
Basket class >> new [
	Created := Created + 1.
	^ super new
]

{ #category : #accessing }
Basket class >> default [
	^ Default ifNil: [ Default := self new ]
]

{ #category : #initialization }
Basket >> initialize [
	items := OrderedCollection new
]

{ #category : #adding }
Basket >> add: aPrice [
	items add: aPrice
]

{ #category : #accessing }
Basket >> total [
	| sum |
	sum := 0.
	items do: [ :each | sum := sum + each ].
	^ sum
]

{ #category : #printing }
Basket >> describe [
	| stream |
	stream := WriteStream on: String new.
	stream nextPutAll: 'items: '; print: items size.
	^ stream contents
]
```

```tonel
"A basket of priced items. Created counts the baskets made, written by Basket class >> new;
Default is each process's own default basket."
Class {
	#name : #Basket,
	#superclass : #IdentityObject,
	#instVars : [ 'items' ],
	#classVars : [ 'local Default := [ self new ]', 'TaxRate', 'var Created' ],
	#category : 'Legacy-Shop'
}

{ #category : #'class initialization' }
Basket class >> initialize [
	TaxRate := 20.
	Created := 0
]

{ #category : #'instance creation' }
Basket class >> new [
	Created := Created + 1.
	^ super new
]

{ #category : #accessing }
Basket class >> default [
	^ Default
]

{ #category : #initialization }
Basket >> initialize [
	items := OrderedCollection new
]

{ #category : #adding }
Basket >> add: aPrice [
	items add: aPrice
]

{ #category : #accessing }
Basket >> total [
	| var sum |
	sum := 0.
	items do: [ :each | sum := sum + each ].
	^ sum
]

{ #category : #printing }
Basket >> describe [
	| stream |
	stream := StringBuilder new.
	stream nextPutAll: 'items: '; print: items size.
	^ stream contents
]
```

`manytalk convert` marked `var sum`, `var Created` and `var Default`. By hand: the root,
`'local Default := [ self new ]'` in place of `var Default`, and `^ Default`. `WriteStream on:
String new` could stay, since it answers a `StringBuilder`; `StringBuilder new` says so directly.

### 5. Behaviour the kernel lacks, and values

Run the tests; what fails at run time is mostly classic protocol the kernel does not have or does
differently. The common ones:

```smalltalk refused
'abc' at: 1 put: $z
"=> MessageNotUnderstood"
```

```smalltalk run
| builder |
builder := StringBuilder new.
builder nextPutAll: 'items: '; print: 2.
builder contents
"=> 'items: 2'"
```

```smalltalk refused
#(3 1 2) at: 1 put: 9
"=> ImmutableError"
```

```smalltalk run
| numbers |
numbers := Array withAll: #(3 1 2).
numbers at: 1 put: 9.
{ numbers. #(3 1 2) sorted. #abc = 'abc' }
"=> #(#(9 1 2) #(1 2 3) false)"
```

Strings are values (build text with `StringBuilder`, which `WriteStream on: String new` and
`String new writeStream` answer), array literals are values too (`#(1 2) = { 1. 2 }` is
false, storing into one or its copy signals: build a mutable Array with `asArray` or a brace array), nothing sorts in place
(`sorted`, `sorted:` answer a new Array), a Symbol never equals a String. The full list, with
processes, time, streams and conveniences:
[references/classic-differences.md](references/classic-differences.md). When a selector is
missing, look for the kernel's own with `implementors` and `find_class`; otherwise write the method
in the application, or as an extension of the kernel class under `*Legacy-Shop`, which may add a
selector the class does not understand but never override one.

Once it runs, consider the classes that are really values: immutable after construction, compared
by content, often with hand-written `=` and `hash`. As a value class (`#kind : #value`, `#fields`,
a factory over `basicNew` and `complete`, the `=` and `hash` methods deleted) they cross process
boundaries freely. That is a refactoring of the class and its callers, not a conversion step:
`manytalk:language`, section 4.

### 6. Prove it

```sh
manytalk build --project .          # 0 errors; the load step runs the class-side initialize methods
manytalk lint --project .           # capture plans, boundary captures, comments; exit 1 on findings
manytalk lint --project . --fix     # rewrites plan selectors, removes redundant snapshot names
manytalk test --project .           # every test of the application's packages, in fresh processes
```

`lint` reports the application's packages only. Its `boundary-capture` findings (a block sent to
`future`, `fork:` or another boundary operation that captures `self` of an identity class, or a
`var` cell no plan names) have no automatic fix: bind the values to temporaries before the block,
or name the cell in the `under:` plan (`manytalk:concurrency`). In a live image, the same loop
runs through the tools: `run_tests` in the image, then `manytalk test --project .` for the files
(`manytalk:workflow`).
