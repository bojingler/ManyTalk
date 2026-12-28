"I multiply and divide natural numbers of any length in steps that are short for everybody else.

One multiplication or division of Integers is one primitive, and its work grows with the product of
both lengths: with half a million digits on either side it takes seconds. Nobody can cancel the
process meanwhile, and a collection that another process calls waits for it. So I take a long
product or quotient apart and never ask a primitive for more than mostWork. Between two of them the
process can be interrupted. The answers are those of * and of // and \\, and the work stays about
the same.

Numbers that come from a text or go into one use me (Integer class >> base:digits:at:, printString,
NumberParts), because somebody else may choose their length. Only product:by: and quotient:by: ask
for a multiplication or a division that can be long, so a test can count there."
Class {
	#name : #LongArithmetic,
	#superclass : #IdentityObject,
	#category : 'Kernel-Numbers'
}

{ #category : #constants }
LongArithmetic >> mostWork [
	"The largest product of two lengths in bytes that one primitive is asked for: some four million
	steps of one limb of 32 bits, a few milliseconds."
	^ 67108864
]

{ #category : #private }
LongArithmetic >> lengthOf: anInteger [
	"The bytes of anInteger, a natural number: 8 for every SmallInteger, fewer than which no
	LargeInteger has, and for a LargeInteger those of its two's complement."
	^ anInteger isSmallInteger ifTrue: [ 8 ] ifFalse: [ anInteger basicSize ]
]

{ #category : #private }
LongArithmetic >> lengthOfQuotient: anInteger by: divisor [
	"At least as many bytes as anInteger // divisor has."
	^ (self lengthOf: anInteger) - (self lengthOf: divisor) + 2 max: 8
]

{ #category : #private }
LongArithmetic >> product: anInteger by: another [
	^ anInteger * another
]

{ #category : #private }
LongArithmetic >> quotient: anInteger by: divisor [
	^ anInteger // divisor
]

{ #category : #arithmetic }
LongArithmetic >> times: anInteger by: another [
	"anInteger * another. The longer factor is halved until the work is within mostWork, so that the
	pieces have about equal sides and little is copied to add them up."
	| length bits high |
	length := self lengthOf: anInteger.
	length * (self lengthOf: another) <= self mostWork ifTrue: [ ^ self product: anInteger by: another ].
	length < (self lengthOf: another) ifTrue: [ ^ self times: another by: anInteger ].
	bits := length // 2 * 8.
	high := anInteger bitShift: bits negated.
	^ ((self times: high by: another) bitShift: bits) + (self times: anInteger - (high bitShift: bits) by: another)
]

{ #category : #arithmetic }
LongArithmetic >> divide: anInteger by: divisor [
	"{ anInteger // divisor. anInteger \\ divisor }, the divisor above 0."
	| length |
	anInteger < divisor ifTrue: [ ^ { 0. anInteger } ].
	length := self lengthOfQuotient: anInteger by: divisor.
	length * (self lengthOf: divisor) <= self mostWork ifTrue: [
		^ self remainderOf: anInteger by: divisor from: (self quotient: anInteger by: divisor) ].
	^ length * (length + 8) > self mostWork
		ifTrue: [ self divide: anInteger by: divisor lowerBits: length // 2 * 8 ]
		ifFalse: [ self divide: anInteger by: divisor leavingOut: ((self lengthOf: divisor) - length - 8) * 8 ]
]

{ #category : #private }
LongArithmetic >> divide: anInteger by: divisor lowerBits: bits [
	"divide:by: for a long quotient: first what stands above its lowest bits, and what remains goes into
	the lower part."
	| high upper lower |
	high := anInteger bitShift: bits negated.
	upper := self divide: high by: divisor.
	lower := self divide: ((upper at: 2) bitShift: bits) + (anInteger - (high bitShift: bits)) by: divisor.
	^ { ((upper at: 1) bitShift: bits) + (lower at: 1). lower at: 2 }
]

{ #category : #private }
LongArithmetic >> divide: anInteger by: divisor leavingOut: bits [
	"divide:by: for a quotient that is short beside its divisor: from the leading bits of both, without
	the lowest bits of either. That can make it too large by one or two."
	^ self
		remainderOf: anInteger
		by: divisor
		from: (self quotient: (anInteger bitShift: bits negated) by: (divisor bitShift: bits negated))
]

{ #category : #private }
LongArithmetic >> remainderOf: anInteger by: divisor from: aQuotient [
	"{ anInteger // divisor. anInteger \\ divisor }, aQuotient being the first of them or a little more."
	| var quotient var rest |
	quotient := aQuotient.
	rest := anInteger - (self times: quotient by: divisor).
	[ rest < 0 ] whileTrue: [
		quotient := quotient - 1.
		rest := rest + divisor ].
	^ { quotient. rest }
]

{ #category : #arithmetic }
LongArithmetic >> raise: anInteger to: exponent [
	"anInteger raisedTo: exponent, both natural numbers."
	| var result |
	result := 1.
	exponent highBit to: 1 by: -1 do: [ :bit |
		result := self times: result by: result.
		(exponent bitAnd: (1 bitShift: bit - 1)) = 0 ifFalse: [ result := self times: result by: anInteger ] ].
	^ result
]

{ #category : #digits }
LongArithmetic >> base: base digits: count at: aBlock [
	"The Integer that count digits of base write (Integer class >> base:digits:at:). As many as stay a
	SmallInteger are put together one by one, and then neighbours two by two, with one multiplication for
	each pair. So a long number takes a few long multiplications, and not one for each of its digits."
	| size var power var parts |
	size := Integer digitsTogetherIn: base.
	parts := (1 to: count - 1 // size + 1) collect: [ :i | | last |
		last := count - (i - 1 * size).
		Integer base: base digitsFrom: (last - size + 1 max: 1) to: last at: aBlock ].
	power := base raisedTo: size.
	[ parts size > 1 ] whileTrue: [
		parts := self pairsOf: parts times: power.
		parts size > 1 ifTrue: [ power := self times: power by: power ] ].
	^ parts at: 1
]

{ #category : #private }
LongArithmetic >> pairsOf: someIntegers times: power [
	"Each second one of someIntegers times power, plus the one before it; the last one as it is when nothing
	stands behind it (base:digits:at:)."
	^ (1 to: someIntegers size + 1 // 2) collect: [ :i |
		i * 2 > someIntegers size
			ifTrue: [ someIntegers at: i * 2 - 1 ]
			ifFalse: [ (self times: (someIntegers at: i * 2) by: power) + (someIntegers at: i * 2 - 1) ] ]
]

{ #category : #digits }
LongArithmetic >> print: aLargeInteger on: aStream base: base [
	"The digits of aLargeInteger, a natural number, in base, 36 at most. It is divided in two, and each
	part again, until every part is a SmallInteger with as many digits as Integer class >>
	digitsTogetherIn: says: a long number takes a few long divisions, and not one for each of its digits."
	| size powers var parts first |
	size := Integer digitsTogetherIn: base.
	powers := OrderedCollection with: (base raisedTo: size).
	[ self square: powers last mayBeWithin: aLargeInteger ] whileTrue: [
		powers add: (self times: powers last by: powers last) ].
	parts := Array with: aLargeInteger.
	powers reverseDo: [ :power | | halves |
		halves := Array new: parts size * 2.
		parts doWithIndex: [ :part :index | | both |
			both := self divide: part by: power.
			halves at: index * 2 - 1 put: (both at: 1).
			halves at: index * 2 put: (both at: 2) ].
		parts := halves ].
	first := parts findFirst: [ :each | each > 0 ].
	(parts at: first) printOn: aStream base: base.
	first + 1 to: parts size do: [ :index | (parts at: index) printOn: aStream base: base digits: size ]
]

{ #category : #private }
LongArithmetic >> square: power mayBeWithin: aLargeInteger [
	"Whether the square of power can be aLargeInteger or less, by their lengths: false only where it is
	more. To compute the square for that could take four times the work of all the rest."
	power isSmallInteger ifTrue: [ ^ power * power <= aLargeInteger ].
	^ (self lengthOf: power) * 2 - 2 <= (self lengthOf: aLargeInteger)
]
