"I multiply and divide natural numbers of any length in steps that are short for everybody else, and
put long numbers together from their digits and take them apart.

One multiplication or division of Integers is one primitive, and its work grows with the product of
both lengths: with half a million digits on either side it takes seconds. Nobody can cancel the
process meanwhile, and a collection that another process calls waits for it. So I take a long
product or quotient apart and never ask a primitive for more than mostWork. Between two of them the
process can be interrupted. The answers are those of * and of // and \\, and the work stays about
the same.

Numbers that come from a text or go into one use me (Integer class >> base:digits:at:, printString,
NumberParts), because somebody else may choose their length. What I need on the way are Integers and
blocks: they are made whatever region the process has selected for its allocations, also while that
region is lent, sealed or full (§4.12.2). So I have no instances and make no collection, and what I
find goes into a block.

Only product:by: and quotient:by: ask for a multiplication or a division that can be long, so a test
can count there."
Class {
	#name : #LongArithmetic,
	#superclass : #IdentityObject,
	#category : 'Kernel-Numbers'
}

{ #category : #'instance creation' }
LongArithmetic class >> new [
	^ self shouldNotImplement
]

{ #category : #constants }
LongArithmetic class >> mostWork [
	"The largest product of two lengths in bytes that one primitive is asked for: some four million
	steps of one limb of 32 bits, a few milliseconds."
	^ 67108864
]

{ #category : #private }
LongArithmetic class >> lengthOf: anInteger [
	"The bytes of anInteger, a natural number: 8 for every SmallInteger, fewer than which no
	LargeInteger has, and for a LargeInteger those of its two's complement."
	^ anInteger isSmallInteger ifTrue: [ 8 ] ifFalse: [ anInteger basicSize ]
]

{ #category : #private }
LongArithmetic class >> lengthOfQuotient: anInteger by: divisor [
	"At least as many bytes as anInteger // divisor has."
	^ (self lengthOf: anInteger) - (self lengthOf: divisor) + 2 max: 8
]

{ #category : #private }
LongArithmetic class >> product: anInteger by: another [
	^ anInteger * another
]

{ #category : #private }
LongArithmetic class >> quotient: anInteger by: divisor [
	^ anInteger // divisor
]

{ #category : #arithmetic }
LongArithmetic class >> times: anInteger by: another [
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
LongArithmetic class >> divide: anInteger by: divisor into: aBlock [
	"What aBlock answers for anInteger // divisor and anInteger \\ divisor, the divisor above 0."
	| length |
	anInteger < divisor ifTrue: [ ^ aBlock value: 0 value: anInteger ].
	length := self lengthOfQuotient: anInteger by: divisor.
	length * (self lengthOf: divisor) <= self mostWork ifTrue: [
		^ self remainderOf: anInteger by: divisor from: (self quotient: anInteger by: divisor) into: aBlock ].
	^ length * (length + 8) > self mostWork
		ifTrue: [ self divide: anInteger by: divisor lowerBits: length // 2 * 8 into: aBlock ]
		ifFalse: [ self divide: anInteger by: divisor leavingOut: ((self lengthOf: divisor) - length - 8) * 8 into: aBlock ]
]

{ #category : #private }
LongArithmetic class >> divide: anInteger by: divisor lowerBits: bits into: aBlock [
	"divide:by:into: for a long quotient: first what stands above its lowest bits, and what remains goes
	into the lower part."
	| high |
	high := anInteger bitShift: bits negated.
	^ self divide: high by: divisor into: [ :upper :rest |
		self
			divide: (rest bitShift: bits) + (anInteger - (high bitShift: bits))
			by: divisor
			into: [ :lower :last | aBlock value: (upper bitShift: bits) + lower value: last ] ]
]

{ #category : #private }
LongArithmetic class >> divide: anInteger by: divisor leavingOut: bits into: aBlock [
	"divide:by:into: for a quotient that is short beside its divisor: from the leading bits of both,
	without the lowest bits of either. That can make it too large by one or two."
	^ self
		remainderOf: anInteger
		by: divisor
		from: (self quotient: (anInteger bitShift: bits negated) by: (divisor bitShift: bits negated))
		into: aBlock
]

{ #category : #private }
LongArithmetic class >> remainderOf: anInteger by: divisor from: aQuotient into: aBlock [
	"What aBlock answers for anInteger // divisor and anInteger \\ divisor, aQuotient being the first of
	them or a little more."
	| var quotient var rest |
	quotient := aQuotient.
	rest := anInteger - (self times: quotient by: divisor).
	[ rest < 0 ] whileTrue: [
		quotient := quotient - 1.
		rest := rest + divisor ].
	^ aBlock value: quotient value: rest
]

{ #category : #private }
LongArithmetic class >> power: anInteger before: powers [
	"The powers of a base, anInteger the first, each the square of the next; powers are the ones after it, or
	nil. A block that answers the first for true and the others for false: unlike a collection it is made
	where the process may allocate nothing."
	^ [ :isFirst | isFirst ifTrue: [ anInteger ] ifFalse: [ powers ] ]
]

{ #category : #digits }
LongArithmetic class >> base: base digits: count at: aBlock [
	"The Integer that count digits of base write (Integer class >> base:digits:at:). It is put together from
	two parts, and each of them again, with one multiplication for a pair, until a part has few enough digits
	for groups. So a long number takes a few long multiplications, and not one for each of its digits."
	| var length var power var powers |
	length := Integer digitsInGroupsIn: base.
	power := base raisedTo: length.
	powers := self power: power before: nil.
	[ length * 2 < count ] whileTrue: [
		power := self times: power by: power.
		powers := self power: power before: powers.
		length := length * 2 ].
	^ self base: base digitsFrom: 1 to: count at: aBlock powers: powers length: length
]

{ #category : #private }
LongArithmetic class >> base: base digitsFrom: first to: last at: aBlock powers: powers length: length [
	"The Integer of these digits, twice length at most (base:digits:at:). The first of powers is base
	raisedTo: length; powers is nil when they are few enough for groups."
	| middle others |
	powers isNil ifTrue: [ ^ Integer base: base digitsInGroupsFrom: first to: last at: aBlock ].
	middle := last - length.
	others := powers value: false.
	middle < first ifTrue: [
		^ self base: base digitsFrom: first to: last at: aBlock powers: others length: length // 2 ].
	^ (self
		times: (self base: base digitsFrom: first to: middle at: aBlock powers: others length: length // 2)
		by: (powers value: true))
		+ (self base: base digitsFrom: middle + 1 to: last at: aBlock powers: others length: length // 2)
]

{ #category : #digits }
LongArithmetic class >> print: aLargeInteger on: aStream base: base [
	"The digits of aLargeInteger, a natural number, in base, 36 at most. It is divided in two, and each
	part again, until every part is a SmallInteger with as many digits as Integer class >>
	digitsTogetherIn: says: a long number takes a few long divisions, and not one for each of its digits."
	| var power var powers |
	power := base raisedTo: (Integer digitsTogetherIn: base).
	powers := self power: power before: nil.
	[ self square: power mayBeWithin: aLargeInteger ] whileTrue: [
		power := self times: power by: power.
		powers := self power: power before: powers ].
	self print: aLargeInteger on: aStream base: base powers: powers isFirst: true
]

{ #category : #private }
LongArithmetic class >> print: anInteger on: aStream base: base powers: powers isFirst: isFirst [
	"The digits of anInteger, which is below the square of the first of powers, or has no more digits than
	go together when powers is nil. With isFirst nothing stands before them, else they have zeros
	before them, as many as there is room for."
	powers isNil ifTrue: [
		^ isFirst
			ifTrue: [ anInteger printOn: aStream base: base ]
			ifFalse: [ anInteger printOn: aStream base: base digits: (Integer digitsTogetherIn: base) ] ].
	self divide: anInteger by: (powers value: true) into: [ :high :low | | others isEmpty |
		others := powers value: false.
		isEmpty := isFirst and: [ high = 0 ].
		isEmpty ifFalse: [ self print: high on: aStream base: base powers: others isFirst: isFirst ].
		self print: low on: aStream base: base powers: others isFirst: isEmpty ]
]

{ #category : #private }
LongArithmetic class >> square: power mayBeWithin: aLargeInteger [
	"Whether the square of power can be aLargeInteger or less, by their lengths: false only where it is
	more. To compute the square for that could take four times the work of all the rest."
	power isSmallInteger ifTrue: [ ^ power * power <= aLargeInteger ].
	^ (self lengthOf: power) * 2 - 2 <= (self lengthOf: aLargeInteger)
]
