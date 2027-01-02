# Class-side state

*Use. A page of [the language](../language.md), after [Classes](classes.md).
Exact rules: [specification §4.9](../../../spec/foundation_specification.md).*

What belongs to a class and not to one of its objects: class variables, the variables of the class itself, and globals. Every process
can reach it. So it is constant, unless the class's header says something else.

## Constants

A class variable is a constant. The class-side `initialize` sets it, and afterwards every assignment fails:

```smalltalk
Class {
	#name : #Warehouse,
	#superclass : #IdentityObject,
	#classVars : [ 'Limit', 'var Hits', 'once Version := [ ''v'' , 3 printString ]', 'once Settings',
		'local Cache := [ Dictionary new ]', 'dynamic Current := nil' ],
	#category : 'Shop'
}
```

```smalltalk method Warehouse class
initialize
	Limit := 10.
	Hits := 0
```

```smalltalk method Warehouse class
limit: aNumber
	Limit := aNumber
```

```smalltalk
Warehouse limit: 20
"=> ImmutableError: write to a completed value or read-only object"
```

So there is no lazy initialisation with `ifNil:`. Take `once` for it.

A constant holds what every process may share: values, classes, and arrays of them that can't change, from `asReadOnlyCopy`. An object that one
process owns is refused. If `initialize` says `Limit := OrderedCollection new`, `manytalk build` ends with `BoundaryViolation`, and the
browser doesn't take the class: *a class defined at run time may hold only shareable data in its class-side bindings*.

## The other forms

For everything else a word before the name, in the class header, says what kind of state it is:

| In the header | Means | In methods | In standard Smalltalk |
|---|---|---|---|
| `'Limit'` | a constant | `Limit` | a class variable that nobody assigns |
| `'once Version := [ … ]'` | computed at the first reading, then fixed | `Version` | `Version := WriteOnce rule: [ … ] asSafeCallable`, read with `Version value` |
| `'once Settings'` | set once by the program | `Settings := aValue` | `Settings := WriteOnce new` |
| `'local Cache := [ Dictionary new ]'` | one for each process | `Cache at: #answer put: 42` | `Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable` |
| `'dynamic Current := nil'` | given to the processes that a block starts | `Current value: x during: [ … ]` | `Current := DynamicBinding default: nil` |
| `'var Hits'` | one variable for all processes | `Hits := Hits + 1` | the class variable as it is there |

In an application, and for a class made in the browser, use the short form. The long one works only in the kernel's own sources,
whose `initialize` runs while the image is built; elsewhere it fails with `BoundaryViolation`.

A class and one below it can't both have a class variable of one name. A class variable and an entry of `#classInstVars` may share
a name if neither is `once`, `local` or `dynamic`, or if both are and the class variable is in the upper class.

What stands behind `:=` is a block, a literal, or an expression in parentheses. A word and its rule have to fit together:

```smalltalk
Class {
	#name : #Shelf,
	#superclass : #IdentityObject,
	#classVars : [ 'Limit := 10' ],
	#category : 'Shop'
}
"=> 4:27: #classVars entry ""Limit := 10"" must be a variable name, optionally with a form …"
```

### once

```smalltalk method Warehouse class
version
	^ Version
```

```smalltalk method Warehouse class
settings
	^ Settings
```

```smalltalk method Warehouse class
settings: aString
	Settings := aString
```

```smalltalk
Warehouse version
"=> 'v3'"
```

- **With a block,** the first reader computes it. The block must answer something that can be shared, and may do only what
  a transaction may do: no file, no clock, no new process (`TransactionEffectError`), for two processes may compute it at the same
  time. `[ self new ]` suits no class with the inherited `new`; a value's own factory does.
- **Without a block,** the program sets it where it starts. Reading it earlier is an error, and
  `self classVarIsBound: 'Settings'` asks first.
- A second assignment fails.

```smalltalk
Warehouse settings
"=> UnboundBinding: the write-once binding has no value yet, and no rule that gives it one"
```

```smalltalk
Warehouse settings: 'dark'; settings: 'light'
"=> ImmutableError: the write-once cell is already bound"
```

### local

Every process that reads it first gets a value of its own. Without a rule it begins with `nil`. Its block is ordinary code and may do
anything, outside a transaction.

```smalltalk method Warehouse class
cache
	^ Cache
```

```smalltalk
Warehouse cache at: #answer put: 42.
{ Warehouse cache size. [ Warehouse cache size ] future value }
"=> #(1 0)"
```

In such a block a name means what it means in a method: `'once Verbose := [ Level = 3 ]'` reads the value of `Level`, whatever its form. A block that reads
its own variable signals `RecursiveInitialization`, and one that stores into it has decided: `Limit := 10` in the block of `Limit` wins over what the block answers.

### dynamic

`Current value: x during: [ … ]` holds for the block and for the children that it starts:

```smalltalk method Warehouse class
current
	^ Current
```

```smalltalk method Warehouse class
current: anObject during: aBlock
	^ Current value: anObject during: aBlock
```

```smalltalk
{ Warehouse current: #test during: [ [ Warehouse current ] future value ]. Warehouse current }
"=> #(#test nil)"
```

```smalltalk method Warehouse class
current: anObject
	Current := anObject
"=> 2:2: cannot store into Current: it is a dynamic binding …"
```

### var

One variable for all processes, for what can be shared. Each reading and each assignment is atomic by itself. `Hits := Hits + 1` is both, so it
belongs into a [transaction](../library/transactions.md):

```smalltalk method Warehouse class
hit
	^ Transaction atomic: [ Hits := Hits + 1. Hits ]
```

```smalltalk
((1 to: 20) parallelCollect: [ :i | Warehouse hit ]) inject: 0 into: [ :a :b | a max: b ]
"=> 20"
```

Say in the class's comment who writes it.

### Which one when

| You want | Take |
|---|---|
| a number, a table, a name that everybody reads | a constant |
| the same, but computed only when somebody needs it | `once` with a block |
| what the program learns when it starts | `once` without a block |
| a cache or a helper that need not be shared | `local` |
| something that holds for a piece of work and its children | `dynamic` |
| a counter or a switch | `var` |
| a dictionary or a cache that several processes fill | a constant with the `reference` of [a shared collection](../library/shared-collections.md#one-for-the-whole-program) |
| state that many processes change, or that has effects | an [actor](../library/actors.md) that a constant names |

`manytalk inspect corpus` lists the forms that a source tree declares. `manytalk convert` marks the variables that classic code assigns outside
`initialize`.

## When initialize runs

The class-side `initialize` runs once: when the image is built, when the class is made in the browser, or when it gets a
[new version](classes.md#changing-a-class). Then the constants are sealed. In an application it goes package by package, in the order of their
[requirements](packages.md#what-a-package-says), within a package superclasses first, and otherwise by the classes' names.

- An `initialize` that reads a constant of a class that comes later gets `nil`. Take `once` for such a value.
- Only a class's *own* `initialize` runs. One that a subclass inherits doesn't run for the subclass.
- It may not store an object that belongs to its process, as [above](#constants).

## A variable for each class

`#classVars` are shared by a class and its subclasses. With `#classInstVars` every class has its own, and only methods of the class side see
them. They have the same forms:

```smalltalk
Class {
	#name : #Document,
	#superclass : #IdentityObject,
	#classInstVars : [ 'title' ],
	#category : 'Shop'
}
```

```smalltalk method Document class
initialize
	title := self name asString
```

```smalltalk method Document class
title
	^ title
```

```smalltalk
Class {
	#name : #Letter,
	#superclass : #Document,
	#category : 'Shop'
}
```

```smalltalk method Letter class
initialize
	super initialize
```

```smalltalk
{ Document title. Letter title }
"=> #('Document' 'Letter')"
```

Without its own `initialize`, `Letter title` would be `nil`.

## Globals

The names of the classes are globals, and so are `Transcript`, `Processor` and `Smalltalk`. No assignment reaches them:

```smalltalk
Transcript := nil
"=> ImmutableError: write to a completed value or read-only object"
```

`Smalltalk at: #Till put: 3` makes a global or gives one another value, and `Smalltalk at: #Till` reads it. It takes only what can be shared, and
it is a change of the program: not for a method that runs every day, and refused in a transaction. Code that names the global compiles only
after it exists:

```smalltalk
Smalltalk at: #Till put: 3.
Smalltalk at: #Till
"=> 3"
```

```smalltalk
Smalltalk at: #Till put: OrderedCollection new
"=> BoundaryViolation: a process-owned object cannot cross the boundary …"
```

A variable of a class does the same better: its name belongs to somebody, and its form says who may change it.
