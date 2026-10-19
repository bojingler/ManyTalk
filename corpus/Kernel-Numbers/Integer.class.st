"I am the abstract class of exact whole numbers in the #numeric domain. Arithmetic and
comparison are two primitives shared by both representations: integerArithmetic performs the
sending method's binary selector on any pair of Integers (SmallInteger or LargeInteger on either
side) and answers a normalised result (a SmallInteger whenever it fits), integerCompare answers
the ordering. Both fail only when the argument is not an Integer; the method body then coerces
through the argument. Printing, gcd:, / and the remaining protocol are ordinary methods."
Class {
	#name : #Integer,
	#superclass : #Number,
	#kind : #abstract,
	#category : 'Kernel-Numbers'
}

{ #category : #arithmetic }
Integer >> + aNumber [
	<primitive: #integerArithmetic>
	^ aNumber adaptToInteger: self andSend: #+
]

{ #category : #arithmetic }
Integer >> - aNumber [
	<primitive: #integerArithmetic>
	^ aNumber adaptToInteger: self andSend: #-
]

{ #category : #arithmetic }
Integer >> * aNumber [
	<primitive: #integerArithmetic>
	^ aNumber adaptToInteger: self andSend: #*
]

{ #category : #arithmetic }
Integer >> / aNumber [
	"Exact division: an Integer when the division is exact, otherwise a reduced Fraction (§1.5)."
	aNumber isInteger ifFalse: [ ^ aNumber adaptToInteger: self andSend: #/ ].
	aNumber isZero ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ (Fraction numerator: self denominator: aNumber) reduced
]

{ #category : #arithmetic }
Integer >> // aNumber [
	<primitive: #integerArithmetic>
	aNumber isInteger ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ aNumber adaptToInteger: self andSend: #//
]

{ #category : #arithmetic }
Integer >> \\ aNumber [
	<primitive: #integerArithmetic>
	aNumber isInteger ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ aNumber adaptToInteger: self andSend: #\\
]

{ #category : #arithmetic }
Integer >> quo: aNumber [
	<primitive: #integerArithmetic>
	aNumber isInteger ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ aNumber adaptToInteger: self andSend: #quo:
]

{ #category : #arithmetic }
Integer >> rem: aNumber [
	<primitive: #integerArithmetic>
	aNumber isInteger ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ aNumber adaptToInteger: self andSend: #rem:
]

{ #category : #arithmetic }
Integer >> gcd: anInteger [
	"Greatest common divisor, never negative (Euclid)."
	| var a var b var t |
	a := self abs.
	b := anInteger abs.
	[ b = 0 ] whileFalse: [
		t := a \\ b.
		a := b.
		b := t ].
	^ a
]

{ #category : #arithmetic }
Integer >> lcm: anInteger [
	^ (self * anInteger) abs // (self gcd: anInteger)
]

{ #category : #arithmetic }
Integer >> factorial [
	| var result |
	self < 0 ifTrue: [ ^ self error: 'factorial of a negative number' ].
	result := 1.
	2 to: self do: [ :each | result := result * each ].
	^ result
]

{ #category : #'bit manipulation' }
Integer >> bitAnd: anInteger [
	<primitive: #integerArithmetic>
	^ self error: 'bitAnd: needs an Integer argument'
]

{ #category : #'bit manipulation' }
Integer >> bitOr: anInteger [
	<primitive: #integerArithmetic>
	^ self error: 'bitOr: needs an Integer argument'
]

{ #category : #'bit manipulation' }
Integer >> bitXor: anInteger [
	<primitive: #integerArithmetic>
	^ self error: 'bitXor: needs an Integer argument'
]

{ #category : #'bit manipulation' }
Integer >> bitShift: anInteger [
	"Shift left by anInteger bits (right when negative); arithmetic shift for negatives."
	<primitive: #integerArithmetic>
	^ self error: 'bitShift: needs an Integer argument'
]

{ #category : #'bit manipulation' }
Integer >> bitInvert [
	^ -1 - self
]

{ #category : #'bit manipulation' }
Integer >> bitAt: index [
	^ (self bitShift: 1 - index) bitAnd: 1
]

{ #category : #comparing }
Integer >> < aNumber [
	<primitive: #integerCompare>
	^ aNumber adaptToInteger: self andSend: #<
]

{ #category : #comparing }
Integer >> > aNumber [
	<primitive: #integerCompare>
	^ aNumber adaptToInteger: self andSend: #>
]

{ #category : #comparing }
Integer >> <= aNumber [
	<primitive: #integerCompare>
	^ aNumber adaptToInteger: self andSend: #<=
]

{ #category : #comparing }
Integer >> >= aNumber [
	<primitive: #integerCompare>
	^ aNumber adaptToInteger: self andSend: #>=
]

{ #category : #testing }
Integer >> isInteger [
	^ true
]

{ #category : #testing }
Integer >> even [
	^ (self bitAnd: 1) = 0
]

{ #category : #testing }
Integer >> isPowerOfTwo [
	^ self > 0 and: [ (self bitAnd: self - 1) = 0 ]
]

{ #category : #truncation }
Integer >> truncated [
	^ self
]

{ #category : #truncation }
Integer >> rounded [
	^ self
]

{ #category : #truncation }
Integer >> floor [
	^ self
]

{ #category : #truncation }
Integer >> ceiling [
	^ self
]

{ #category : #converting }
Integer >> asInteger [
	^ self
]

{ #category : #converting }
Integer >> asFloat [
	"The nearest Float (round to nearest even), infinity when out of range."
	<primitive: #integerAsFloat>
	self primitiveFailed
]

{ #category : #converting }
Integer >> asCharacter [
	^ Character value: self
]

{ #category : #coercing }
Integer >> adaptToInteger: anInteger andSend: aSelector [
	"Both are Integers, so the primitive could not have failed on representation; the argument
	type was wrong at a deeper level."
	^ self error: 'integer primitive failed for ', aSelector printString
]

{ #category : #coercing }
Integer >> adaptToFraction: aFraction andSend: aSelector [
	"aFraction aSelector self. A Fraction with denominator 1 does not exist in the canonical
	numeric domain, so the mixed operation is computed exactly by Fraction instead."
	^ aFraction performWithInteger: aSelector with: self
]

{ #category : #enumerating }
Integer >> timesRepeat: aBlock [
	| var count |
	count := 1.
	[ count <= self ] whileTrue: [
		aBlock value.
		count := count + 1 ]
]

{ #category : #printing }
Integer >> printOn: aStream base: base [
	| digits var magnitude |
	self < 0 ifTrue: [ aStream nextPut: $- ].
	magnitude := self abs.
	magnitude < base ifTrue: [ ^ aStream nextPut: (Character digitValue: magnitude) ].
	digits := OrderedCollection new.
	[ magnitude > 0 ] whileTrue: [
		digits addFirst: (Character digitValue: magnitude \\ base).
		magnitude := magnitude // base ].
	digits do: [ :each | aStream nextPut: each ]
]

{ #category : #printing }
Integer >> hex [
	^ self printString: 16
]
