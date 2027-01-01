# Value classes

*Use. A page of [the language](../language.md), after [Classes](classes.md).
Exact rules: [specification §1.2 to §1.10](../../../spec/foundation_specification.md).*

A value is its contents. Two amounts of 3 euros are the same amount, whoever made them, and neither can change. Numbers, strings and symbols
are values, and a class of your own can have them too.

In standard Smalltalk you get near to that by custom: a class without methods that change it, and with its own `=` and `hash`. Nobody
holds you to it. In ManyTalk the class's header says it, and then it is so. That is why a value may go into every process.

## Declaring one

```smalltalk
Class {
	#name : #Money,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #amount, #currency ],
	#constraints : { #amount : #number, #currency : #text },
	#category : 'Shop'
}
```

| Key | What it says | If it is missing |
|---|---|---|
| `#kind : #value` | its objects are values | see below |
| `#fields` | the variables, in their order. There are no `#instVars` | none: all its objects are equal |
| `#constraints` | what a field must hold: `#number`, `#integer`, `#text` (a `String`), `#value` (any value), `#identity` (any object that is no value) | anything |
| `#equalityKey` | the fields that count for `=`, such as `[ #amount ]` | all of them |

The superclass is `ValueObject` or a class below it, and `#kind` goes with it. With only one of the two the browser refuses the class.
`manytalk build` lets it pass, but the class has no values then.

## Making one

A method of the class side makes an object with `basicNew`, sets its fields, and sends it `complete`. From then on it is a value:

```smalltalk method Money class
amount: aNumber currency: aString
	^ self basicNew setAmount: aNumber currency: aString; complete
```

```smalltalk method Money
setAmount: aNumber currency: aString
	amount := aNumber.
	currency := aString
```

```smalltalk method Money
+ other
	^ Money amount: amount + other amount currency: currency
```

```smalltalk method Money
amount
	^ amount
```

```smalltalk method Money
printOn: aStream
	aStream print: amount; space; nextPutAll: currency
```

```smalltalk
(Money amount: 3 currency: 'EUR') + (Money amount: 4 currency: 'EUR')
"=> 7 EUR"
```

`complete` checks the fields. Nothing can be stored afterwards, neither by a method nor from outside:

```smalltalk
Money amount: 'three' currency: 'EUR'
"=> ValueConstructionError: completion rejected for Money"
```

```smalltalk
(Money amount: 3 currency: 'EUR') setAmount: 4 currency: 'EUR'
"=> ImmutableError: write to a completed value or read-only object"
```

- There is no `new`, for it would answer a value without contents.
- Don't forget `complete`. Without it the object is no value yet: it equals nothing, and stays in its process.
- `Money fromFields: #(3 'EUR')` does the same without a method of yours.
- `copy` answers the value itself.
- A condition that `#constraints` can't express belongs into the method of the class side, before `basicNew`.

## Comparing

The fields decide, and no method of yours:

```smalltalk
| three |
three := Money amount: 3 currency: 'EUR'.
{ three = (Money amount: 3 currency: 'EUR'). three == (Money amount: 3 currency: 'EUR'). three = (Money amount: 3 currency: 'CHF') }
"=> #(true true false)"
```

```smalltalk method Money
= other
	^ amount = other amount
"=> ProtectedSemanticsError: = and hash of a value are operations of the runtime: no class of the value branch defines them …"
```

- To compare by less, name the fields in `#equalityKey`. To compare in another way, write a message with another name, such as
  `sameAmountAs:` or `<`.
- **`==` compares all contents exactly,** also fields that are no part of the key. `1` and `1.0` are `=`, but not `==`.
- A field with an identity object counts as that very object. What is in the object doesn't matter.
- Values of two classes are never equal, not even if one class is below the other, or if one is a new version of the other. The
  [numbers](#numbers) are the one exception.

```smalltalk
Class {
	#name : #Tagged,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #key, #note ],
	#equalityKey : [ #key ],
	#category : 'Shop'
}
```

```smalltalk
| a b |
a := Tagged fromFields: #(1 'first').
b := Tagged fromFields: #(1 'second').
{ a = b. a hash = b hash. a == b }
"=> #(true true false)"
```

## What a field holds

Anything that exists already: a value, or an identity object. A value with an identity object in it is no less a value, but it doesn't
change who may use that object. So it goes into another process only if everything in it may:

```smalltalk
| order |
order := Tagged fromFields: { 7. OrderedCollection new }.
[ order key ] future value
"=> BoundaryViolation: the block cannot be spawned: it captures order (a Tagged) …"
```

A value can't contain itself, for it is finished only after everything in it.

## Classes below a value class

A subclass has the fields of its superclass first, and then its own. Its key is all of them, unless its header names one, and the
constraints of the superclass hold in it too:

```smalltalk
Class {
	#name : #Price,
	#superclass : #Money,
	#kind : #value,
	#fields : [ #per ],
	#category : 'Shop'
}
```

```smalltalk
| price |
price := Price fromFields: #(3 'EUR' 'kg').
{ price. price = (Price fromFields: #(3 'EUR' 'box')). price = (Money amount: 3 currency: 'EUR') }
"=> #(3 EUR false false)"
```

`#kind : #abstract` makes a class for what several value classes have in common. In a file it may have `#fields`, which its subclasses get; the
browser takes none there. A class that only computes, without objects, is an abstract one as well.

The browser refuses a subclass of `String`, of a number, or of another class whose literals are values.

## Numbers

Numbers of every kind belong together: they are equal if they are mathematically equal, and then they have the same `hash`.

```smalltalk
{ 1 = 1.0. 1 == 1.0. (1/2) = 0.5. 1.5s1 = 1.50s2. 0.1 + 0.2 = 0.3. 0.1s1 + 0.2s1 = 0.3s1. (1/3) = 0.3333333333333333 }
"=> #(true false true true false true false)"
```

- A `Float` counts as exactly the number that its 64 bits stand for. That is why the sum of `0.1` and `0.2` isn't `0.3`.
- `<`, `max:` and the like compare in the same exact way. `max:` answers one of the two as it is: `3 max: 2.5` is `3`.
- `Float nan` equals itself, and is greater than every other number. `ieeeEquals:`, `ieeeLessThan:` and `ieeeLessOrEqual:` compare as the
  processor does.
- `6 / 2` is the integer 3, and `7 / 2` a `Fraction`. `//` and `\\` round down, `quo:` and `rem:` towards zero.

## Which classes are value classes

Of the kernel's: numbers, `Character`, `String`, `Symbol`, `ByteArray`, `LiteralArray`, `Interval`, `Association`, `Point`, and the classes of
`nil`, `true` and `false`. `anObject isValue` and `aClass isValueClass` answer for every other.

So `(1 to: 3) == (1 to: 3)` is true, and so is `(#a -> 1) == (#a -> 1)`.

## While a program runs

A program can make a value class too. It gets the class as an answer, and the class has no name among the globals:

```smalltalk
| point |
point := ValueClass named: #Spot fields: #(x y) equalityKey: #(x y).
(point fromFields: #(1 2)) = (point fromFields: #(1 2))
"=> true"
```

To change the fields of a class that exists, make [a new version](classes.md#changing-a-class).
