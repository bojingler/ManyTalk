# Classes

*Use. A page of [the language](../language.md). Learn it first: [2. Your first class](../../learn/02-your-first-class.md).
Exact rules: [specification §1 and §28.3](../../../spec/foundation_specification.md).*

What a class can say about itself, and what every object can do because of it. Classes whose objects are their contents have a page of
their own, [Value classes](values.md), and so has the state of the [class side](class-side.md).

## Three branches

Every class is below one of three. None is directly below `Object`:

| Superclass | Its objects | Take it for |
|---|---|---|
| `IdentityObject` | are themselves, whatever they contain, and can change | accounts, collections, connections, and nearly every class of an application |
| `ValueObject` | are their contents, and never change | amounts, dates, points, names: [Value classes](values.md) |
| `RemoteObject` | live in one place and are used from others | the extension TESSERA |

```smalltalk
Class {
	#name : #Account,
	#superclass : #Object,
	#category : 'Shop'
}
"=> InvalidDeclaration: superclass: Object has exactly three direct subclasses, ValueObject, IdentityObject and RemoteObject …"
```

`isValue` asks an object for its branch. A class itself is an identity object, also if its objects are values.

An object with identity belongs to the process or the actor that has made it. How others get at it is in the library, from
[plans](../library/plans.md) on.

## The class header

Other Smalltalks make a class with a message such as `subclass:instanceVariableNames:…`. ManyTalk's classes don't understand it: a class is
a text, its *header*. You see it in the browser above the class's comment, and it stands at the beginning of the class's
[file](packages.md#a-class-file).

```smalltalk
Class {
	#name : #Account,
	#superclass : #IdentityObject,
	#instVars : [ 'balance' ],
	#classVars : [ 'Limit' ],
	#category : 'Shop'
}
```

| Key | What it says | If it is missing |
|---|---|---|
| `#name` | the class's name | an error |
| `#superclass` | the superclass's name | an error |
| `#kind` | `#identity`, `#value` or `#abstract` | `#identity` |
| `#instVars` | the instance variables. Each object has its own, and they begin with `nil` | none |
| `#classVars`, `#classInstVars` | the state of the [class side](class-side.md) | none |
| `#fields`, `#equalityKey`, `#constraints` | the contents of a [value](values.md) | see there |
| `#type` | the form of the objects' [numbered slots](#objects-with-numbered-slots) | `#normal` |
| `#escapeSchema` | what of an exception [crosses](#exceptions-that-cross) into another process | a description crosses |
| `#exportProjection` | what such a description tells of an object of this class | nothing but its class |
| `#category` | a word for the reader, by custom the package's name | none |
| `#comment` | the class's comment, if it doesn't stand before the header | none |

A name is written as a symbol or as a string. A key that ManyTalk doesn't know, such as `#sharedPools`, stays in the text and has no effect.

**An abstract class** leaves some of its methods to its subclasses, as in other Smalltalks:

```smalltalk
Class {
	#name : #Document,
	#superclass : #IdentityObject,
	#category : 'Shop'
}
```

```smalltalk method Document
title
	^ self subclassResponsibility
```

```smalltalk
Document new title
"=> Error: This method is the responsibility of a subclass"
```

With `#kind : #abstract` nobody can make an object of the class at all. That is meant for classes [below `ValueObject`](values.md). Below
`IdentityObject` only a file can say so, without `#instVars`, and the browser refuses it.

`nil`, `true` and `false` have classes without subclasses, and so have `WeakArray` and `Ephemeron`.

## Making objects

`new` makes an object and sends it `initialize`, as in Pharo. It answers what `initialize` answers, so that method ends without a `^`.
`basicNew` leaves `initialize` out.

```smalltalk method Account
initialize
	balance := 0
```

```smalltalk method Account
balance
	^ balance
```

```smalltalk method Account
deposit: anAmount
	balance := balance + anAmount
```

```smalltalk
{ Account new balance. Account basicNew balance }
"=> #(0 nil)"
```

A subclass that has its own `initialize` begins it with `super initialize`.

### Objects with numbered slots

`new: 3` makes an object with three numbered slots beside its variables. `basicAt:`, `basicAt:put:` and `basicSize` reach them; messages with
better names are yours to write.

| `#type` | A slot holds |
|---|---|
| `#normal`, `#variable` | any object |
| `#bytes` | a number from 0 to 255 |
| `#words` | an integer from 0 to `SmallInteger maxVal` |
| `#weak`, `#ephemeron` | an object that it doesn't keep alive: see [Weak references](../language.md#weak-references) |

```smalltalk
Class {
	#name : #Row,
	#superclass : #IdentityObject,
	#type : #bytes,
	#category : 'Shop'
}
```

```smalltalk
| row |
row := Row new: 3.
row basicAt: 1 put: 255.
{ row basicAt: 1. row basicSize }
"=> #(255 3)"
```

```smalltalk
(Row new: 3) basicAt: 1 put: 256
"=> Error: Improper store into indexable object"
```

## Comparing

`==` asks whether two names mean the same object. `=` does the same, unless the class says otherwise. A class that defines `=` defines `hash`
too, so that equal objects have equal hashes:

```smalltalk method Account
= anObject
	^ self class == anObject class and: [ balance = anObject balance ]
```

```smalltalk method Account
hash
	^ balance hash
```

```smalltalk
{ Account new = Account new. Account new == Account new. Account new ~= Account new }
"=> #(true false false)"
```

In other Smalltalks a class can define all of these messages as it likes. In ManyTalk the rest follows from `=`:

- **An object with identity never equals a value.** Your `=` isn't even asked. So it can count on getting an object with identity.
- `~=` is the opposite of `=`, and `~~` of `==`. No class defines `==`, `~~`, `~=` or `identityHash`.

```smalltalk
{ Account new = 0. 0 = Account new. Account new = nil }
"=> #(false false false)"
```

```smalltalk method Account
~= anObject
	^ true
"=> 1:1: ~= cannot be defined in Account: ==, ~~, ~= and identityHash are operations of the runtime …"
```

An object whose `=` depends on what can change is lost in a `Set` or a `Dictionary` when it changes. A [value](values.md) can't.

## Copying

`copy` makes a new object whose variables mean the same objects. Then it sends the new one `postCopy`: there a class copies what
each object must have for itself. `deepCopy` copies the objects that it reaches as well. Values, classes, blocks and actors that it reaches
stay as they are, and so do the storages that several processes share, such as a `SharedStorage`. A block, a class or a future that is itself
asked for a copy signals `ProtectedObjectError`: [there is only the one](../library/reflection.md#what-is-protected-and-why).

```smalltalk
Class {
	#name : #Basket,
	#superclass : #IdentityObject,
	#instVars : [ 'items' ],
	#category : 'Shop'
}
```

```smalltalk method Basket
initialize
	items := OrderedCollection new
```

```smalltalk method Basket
items
	^ items
```

```smalltalk method Basket
postCopy
	items := items copy
```

```smalltalk
| first second |
first := Basket new.
second := first copy.
second items add: 'apple'.
{ first items size. second items size }
"=> #(0 1)"
```

If another process may change the object meanwhile, because it lies in a shared region, `copy` reads it in a transaction. So
`postCopy` does nothing that a [transaction refuses](../library/transactions.md#what-is-refused-inside).

## Messages by name

`perform:`, `perform:with:` and `perform:withArguments:` send a message whose name is a symbol. `respondsTo:` asks first. If nobody has
written the method, `doesNotUnderstand:` gets the message, and signals `MessageNotUnderstood`. A class can have its own. The comparisons that
belong to the runtime never arrive there.

```smalltalk
{ 3 perform: #+ with: 4. 3 respondsTo: #foo. Account canUnderstand: #balance }
"=> #(7 false true)"
```

`instVarNamed:` and `instVarNamed:put:` reach a variable from outside, for tools. An object can't change its class, and `become:` is refused.

## Changing a class

Save a method, and every object of the class has it at once. With the header it depends on what you change:

| In the header | What happens |
|---|---|
| the category, the comment, one more class variable | it is changed in place |
| instance variables: one more, one less, another order, another name | it is changed in place, and so is every object that exists, at once |
| everything else: the superclass, the kind, the type, fields, constraints, a class variable removed or with another form | a **new version** of the class |
| the name | refused. Define the class under its new name, and remove the old one |

After a change the image means what its files mean. If a method used a global by the name of a new class variable, in the class or in one
below it, on either side, it means the variable from now on, and the answer names the method. A new version names them too, also where a
variable was left out and a method means the global of its name now. A class variable whose name a class variable above or below has is
refused. One whose name the rule of another variable uses (`'local Cache := [ Sizes new ]'` and a new `Sizes`) needs another name, or a
new version: what the rule has made would go on with the old one.

### One more instance variable

Write it into the header, behind the others, and save. A program does the same with a `ClassUpdate`:

```smalltalk
| basket |
basket := Basket new.
PackageManager apply: (ClassUpdate
	className: #Basket
	definition: 'Class {
		#name : #Basket,
		#superclass : #IdentityObject,
		#instVars : [ ''items'', ''owner'' ],
		#category : ''Shop'' }'
	comment: nil).
basket instVarNamed: 'owner'
"=> nil"
```

- **The variable holds `nil` in every object that existed.** What the objects had stays, and so does their identity. No method of theirs
  runs, `initialize` neither. So let a method that reads the variable expect `nil`, or go through the objects and fill it.
- The change is made as a whole or not at all. With `className:definition:comment:methods:` the methods that use the variable come along,
  each `{ side. source. category }`, and one of a class below with its class's name as a fourth element.
- Everything waits while it is made, about as long as one garbage collection of the whole memory takes.
- A transaction that runs while classes change may begin again, also one that has nothing to do with them. Both come to an end: after some
  such restarts the next change waits for the transaction.
- It needs room for a copy of what is alive. If that is missing below a limit that you have set yourself (`--heap-limit`), the change is
  refused. The sentence says how much is missing: start the program with a larger limit, or with none.
- A method that used a class variable of any form or a global of the same name means the new variable from now on. The answer names
  each of them.

### Variables that go, move or get another name

Write the variables into the header as they shall be, in any order. Each object keeps what it has in every variable that stays, and the
objects of the classes below follow, whatever variables these have of their own.

- **A variable that you leave out is gone, and the values that the objects have in it are gone too.** The browser asks first, if any object has
  one. A program isn't asked, and the values go. If yours asks somebody, it says what it has told them:
  `className:definition:comment:methods:renamed:removed:` with `{ #items -> 3 }` is refused if more than 3 objects have a value by then. Methods that use the variable have to come along corrected, those of classes below too, or go first. Otherwise
  nothing happens, and the sentence names them. Code that runs at that moment gets a `FieldRemoved` error if it still reaches for the variable.
- **If one goes and another one comes, say whether the new one is the old one under another name.** ManyTalk doesn't guess: a wrong guess would
  lose the values, or leave them under a name that they were not meant for. The browser asks, and a program says it with `renamed`.
- **A new name comes into the methods by itself.** Each method that uses the variable, in the class and in those below it, has the new name in its
  source afterwards. One that has an argument or a temporary of this name can't get it so: the change is refused and names the method, and
  you send it corrected with the change. A name in a comment or in a string stays as it is.
- **Another order is only that:** every value stays.

```smalltalk
| basket |
basket := Basket new.
basket items add: 'apple'.
PackageManager apply: (ClassUpdate
	className: #Basket
	definition: 'Class {
		#name : #Basket,
		#superclass : #IdentityObject,
		#instVars : [ ''contents'' ],
		#category : ''Shop'' }'
	comment: nil
	methods: #()
	renamed: { #items -> #contents }).
basket items size
"=> 1"
```

The method `items` now reads `contents`, and so do the other methods of the class. `renamed: #()` says that none is the same: the values in
`items` are gone, and `contents` holds `nil`. Without `renamed:` the header is refused, and the sentence shows what to send.

The answer's `report` says what has happened: `` `items` is called `contents` now in 1 object, and its values stay. Basket>>initialize, Basket>>items and
Basket>>postCopy use the new name now ``.

The type, the superclass and the kind of a class need a new version.

An exception class with an [escape schema](#exceptions-that-cross) names all its variables there: change both, and make a new version.

### A new version

ManyTalk never makes a new version by itself. Saving a header that needs one is refused, and the browser offers **Create new version**.

A new version is a new class under the old name. It gets the methods of the old one, compiled anew, and its `initialize` on the class side
runs. If one method doesn't compile, nothing happens. Afterwards:

- The name means the new version, also in the methods that are there already.
- **The objects that exist keep the old one,** with its variables and its methods. The old version stays in the image, marked *retired*.
  Nothing carries its objects over: make new ones from them, or start the program again from its files.
- A value of the old version never equals one of the new: [an example](../../understand/programming-model/07-value-versions.md).

A class with subclasses gets no new version in a running image. Change its file, and build again. Of the kernel's classes only the comment and
the category can be changed.

## Exceptions that cross

An exception belongs to the process that signals it. When it leaves its process or a transaction, something else arrives in its place. If the
class says nothing, that is a description: an `IndependentFailure` from a [future](../library/futures.md#errors), a `TransactionFailure` from a
[transaction](../library/transactions.md#errors).

With `#escapeSchema` a new exception of the same class arrives, with the variables that the header names:

```smalltalk
Class {
	#name : #OutOfStock,
	#superclass : #Error,
	#instVars : [ 'missing' ],
	#escapeSchema : {
		#tag : #OutOfStock,
		#delivery : #typed,
		#fields : { #messageText : #immutableText, #missing : #scalar } },
	#category : 'Shop'
}
```

```smalltalk method OutOfStock
missing
	^ missing
```

```smalltalk method OutOfStock
missing: aNumber
	missing := aNumber
```

```smalltalk
[ [ OutOfStock new missing: 3; signal: 'no apples' ] future value ]
    on: OutOfStock
    do: [ :e | { e missing. e messageText } ]
"=> #(3 'no apples')"
```

| Key | What it says |
|---|---|
| `#tag` | the name that the description has |
| `#delivery` | `#typed`: an exception of this class arrives. `#descriptive`, or no such key: a description arrives, with the fields |
| `#fields` | the variables that go along, each with its kind |
| `#omitting` | the variables that stay, each with the value it has on arrival: `{ #order : nil }`. `messageText` arrives even if it stands here |
| `#causalLimit` | how many causes are described with it |
| `#resumption`, `#summary` | what a [supervised child](../../understand/programming-model/33-supervised-child.md) may be answered, and what its offer leaves out |

| The kind of a field | The variable holds |
|---|---|
| `#scalar` | a number, a character, `true` or `false` |
| `#immutableText` | a string or a symbol |
| `#immutableBytes` | a `ByteArray` |
| `#completedValue`, `#optional` | any value that holds only values |
| `#boundedSequence` | a literal array |
| `#survivingReference` | an object that may cross anyway, such as a class. Out of a transaction also one that was there before it |
| `#projection` | any object. What arrives describes it, by the `#exportProjection` of its class |

`nil` fits all of them. If a variable holds something else, a description arrives instead.

Every variable of the exception stands in one of the two lists, `messageText` included, and a subclass has a schema of its own:

```smalltalk
Class {
	#name : #OutOfBread,
	#superclass : #Error,
	#instVars : [ 'missing' ],
	#escapeSchema : { #tag : #OutOfBread, #fields : { #messageText : #immutableText } },
	#category : 'Shop'
}
"=> InvalidDeclaration: invalid class definition: escape schema of OutOfBread does not account for the instance variable missing: declare it as a field or omit it explicitly …"
```

`#exportProjection : { #fields : { #number : #scalar }, #limits : { #depth : 4 } }` takes the same kinds. Its limits are `#depth`, `#nodes`,
`#bytes` and `#sequenceLength`. Examples 16 to 19 of the [programming model](../../understand/programming-model/README.md) show both at work.
