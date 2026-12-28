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

{ #category : #'instance creation' }
Integer class >> base: base digits: count at: aBlock [
	"The Integer that count digits of base, 36 at most, write, the most significant first: aBlock answers
	the value of the one at an index. As many as stay a SmallInteger are put together one by one, and then
	neighbours two by two, with one multiplication for each pair. So a long number takes a few long
	multiplications, and not one for each of its digits."
	| size var power var parts |
	size := self digitsTogetherIn: base.
	count <= size ifTrue: [ ^ self base: base digitsFrom: 1 to: count at: aBlock ].
	parts := (1 to: count - 1 // size + 1) collect: [ :i | | last |
		last := count - (i - 1 * size).
		self base: base digitsFrom: (last - size + 1 max: 1) to: last at: aBlock ].
	power := base raisedTo: size.
	[ parts size > 1 ] whileTrue: [
		parts := self pairsOf: parts times: power.
		parts size > 1 ifTrue: [ power := power * power ] ].
	^ parts at: 1
]

{ #category : #'instance creation' }
Integer class >> pairsOf: someIntegers times: power [
	"Each second one of someIntegers times power, plus the one before it; the last one as it is when nothing
	stands behind it (base:digits:at:)."
	^ (1 to: someIntegers size + 1 // 2) collect: [ :i |
		i * 2 > someIntegers size
			ifTrue: [ someIntegers at: i * 2 - 1 ]
			ifFalse: [ (someIntegers at: i * 2) * power + (someIntegers at: i * 2 - 1) ] ]
]

{ #category : #'instance creation' }
Integer class >> base: base digitsFrom: first to: last at: aBlock [
	"The Integer of a few digits, one by one (base:digits:at:)."
	| var value |
	value := 0.
	first to: last do: [ :index | value := value * base + (aBlock value: index) ].
	^ value
]

{ #category : #'instance creation' }
Integer class >> digitsTogetherIn: base [
	"How many digits of base, 36 at most, are a SmallInteger whatever they are: (10 raisedTo: 18) and
	(36 raisedTo: 11) are."
	^ base <= 10 ifTrue: [ 18 ] ifFalse: [ 11 ]
]

{ #category : #'instance creation' }
Integer class >> readFrom: aStringOrStream [
	"The Integer written in decimal at the start of aStringOrStream, a String or a ReadStream of
	Characters read from its position (Pharo's; slice WS-L1a): an optional - and decimal digits,
	separators before them skipped; a stream is left right after the digits. InvalidArgument when
	there are no digits, a stream left where it was. Number class >> readFrom: reads every
	numeric literal."
	| stream start var negative digits value |
	stream := aStringOrStream isString
		ifTrue: [ ReadStream on: aStringOrStream ]
		ifFalse: [ aStringOrStream ].
	start := stream position.
	[ stream atEnd not and: [ stream peek isSeparator ] ] whileTrue: [ stream next ].
	negative := stream atEnd not and: [ stream peek = $- ].
	negative ifTrue: [ stream next ].
	digits := OrderedCollection new.
	[ stream atEnd not and: [ stream peek isDigit ] ] whileTrue: [ digits add: stream next digitValue ].
	digits isEmpty ifTrue: [
		stream position: start.
		^ InvalidArgument signal: 'no integer to read' ].
	value := self base: 10 digits: digits size at: [ :index | digits at: index ].
	^ negative ifTrue: [ value negated ] ifFalse: [ value ]
]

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
	(aNumber isNumber and: [ aNumber isZero ]) ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ aNumber adaptToInteger: self andSend: #//
]

{ #category : #arithmetic }
Integer >> \\ aNumber [
	<primitive: #integerArithmetic>
	(aNumber isNumber and: [ aNumber isZero ]) ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ aNumber adaptToInteger: self andSend: #\\
]

{ #category : #arithmetic }
Integer >> quo: aNumber [
	<primitive: #integerArithmetic>
	(aNumber isNumber and: [ aNumber isZero ]) ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ aNumber adaptToInteger: self andSend: #quo:
]

{ #category : #arithmetic }
Integer >> rem: aNumber [
	<primitive: #integerArithmetic>
	(aNumber isNumber and: [ aNumber isZero ]) ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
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
	anInteger isInteger ifFalse: [ ^ self error: 'bitAnd: needs an Integer argument' ].
	^ anInteger adaptToInteger: self andSend: #bitAnd:
]

{ #category : #'bit manipulation' }
Integer >> bitOr: anInteger [
	<primitive: #integerArithmetic>
	anInteger isInteger ifFalse: [ ^ self error: 'bitOr: needs an Integer argument' ].
	^ anInteger adaptToInteger: self andSend: #bitOr:
]

{ #category : #'bit manipulation' }
Integer >> bitXor: anInteger [
	<primitive: #integerArithmetic>
	anInteger isInteger ifFalse: [ ^ self error: 'bitXor: needs an Integer argument' ].
	^ anInteger adaptToInteger: self andSend: #bitXor:
]

{ #category : #'bit manipulation' }
Integer >> bitShift: anInteger [
	"Shift left by anInteger bits (right when negative); arithmetic shift for negatives. An Error where
	there is no room for the answer, whose length anInteger says."
	<primitive: #integerArithmetic>
	anInteger isInteger ifFalse: [ ^ self error: 'bitShift: needs an Integer argument' ].
	self = 0 ifTrue: [ ^ 0 ].
	anInteger class == SmallInteger ifFalse: [
		"No number has as many bits: to the right all of them are gone."
		anInteger negative ifTrue: [ ^ self negative ifTrue: [ -1 ] ifFalse: [ 0 ] ].
		^ self error: 'no room for the answer of bitShift:' ].
	^ self error: 'no room for the answer of bitShift: ' , anInteger printString
]

{ #category : #'bit manipulation' }
Integer >> bitInvert [
	^ -1 - self
]

{ #category : #'bit manipulation' }
Integer >> bitAt: index [
	^ (self bitShift: 1 - index) bitAnd: 1
]

{ #category : #'bit manipulation' }
Integer >> bitAt: index put: aBit [
	"The Integer that is the receiver with its bit index (1 the lowest) set to aBit, 0 or 1, in
	two's complement (Pharo's); the receiver is a value and stays as it is."
	| mask |
	mask := 1 bitShift: index - 1.
	^ aBit = 0
		ifTrue: [ self bitAnd: mask bitInvert ]
		ifFalse: [ self bitOr: mask ]
]

{ #category : #'bit manipulation' }
Integer >> allMask: mask [
	"Whether every bit set in mask is set in the receiver."
	^ (self bitAnd: mask) = mask
]

{ #category : #'bit manipulation' }
Integer >> anyMask: mask [
	"Whether a bit set in mask is set in the receiver."
	^ (self bitAnd: mask) ~= 0
]

{ #category : #'bit manipulation' }
Integer >> noMask: mask [
	"Whether no bit set in mask is set in the receiver."
	^ (self bitAnd: mask) = 0
]

{ #category : #'bit manipulation' }
Integer >> highBit [
	"The index of the receiver's highest set bit, 1 the lowest, 0 for 0 (Pharo's); an error for a
	negative receiver, whose two's complement has no highest set bit."
	| var bits var rest |
	self negative ifTrue: [ ^ self error: 'highBit is not defined for a negative Integer' ].
	bits := 0.
	rest := self.
	[ rest >= 16r10000 ] whileTrue: [ rest := rest bitShift: -16. bits := bits + 16 ].
	[ rest > 0 ] whileTrue: [ rest := rest bitShift: -1. bits := bits + 1 ].
	^ bits
]

{ #category : #'bit manipulation' }
Integer >> << shift [
	"The receiver shifted left by shift bits (Pharo's, bitShift:)."
	^ self bitShift: shift
]

{ #category : #'bit manipulation' }
Integer >> >> shift [
	"The receiver shifted right by shift bits, arithmetically (Pharo's, bitShift: negated)."
	^ self bitShift: shift negated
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
Integer >> isPrime [
	"Whether the receiver is a prime number (Pharo's isPrime): trial division by the primes below
	100, then the strong-probable-prime test of Miller and Rabin to the thirteen prime bases from 2
	to 41, which no composite below 3.3 × 10^24 passes (Sorenson and Webster, 2015); above that it
	is a probable-prime test."
	self < 2 ifTrue: [ ^ false ].
	#(2 3 5 7 11 13 17 19 23 29 31 37 41 43 47 53 59 61 67 71 73 79 83 89 97) do: [ :prime |
		self = prime ifTrue: [ ^ true ].
		self \\ prime = 0 ifTrue: [ ^ false ] ].
	self < 10000 ifTrue: [ ^ true ].
	^ #(2 3 5 7 11 13 17 19 23 29 31 37 41) allSatisfy: [ :base | self isStrongProbablePrimeToBase: base ]
]

{ #category : #private }
Integer >> isStrongProbablePrimeToBase: base [
	"Miller and Rabin's test of the odd receiver to base: with receiver - 1 = d × 2^s, d odd,
	base^d is 1 or receiver - 1, or squaring it up to s - 1 times reaches receiver - 1."
	| var d var s var x |
	d := self - 1.
	s := 0.
	[ d even ] whileTrue: [ d := d bitShift: -1. s := s + 1 ].
	x := base raisedTo: d modulo: self.
	(x = 1 or: [ x = (self - 1) ]) ifTrue: [ ^ true ].
	s - 1 timesRepeat: [
		x := x * x \\ self.
		x = (self - 1) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #arithmetic }
Integer >> raisedTo: exponent modulo: modulus [
	"The receiver raised to the non-negative Integer exponent, modulo the positive Integer modulus,
	by repeated squaring with every product reduced (Pharo's)."
	| var result var base var rest |
	result := 1.
	base := self \\ modulus.
	rest := exponent.
	[ rest > 0 ] whileTrue: [
		rest odd ifTrue: [ result := result * base \\ modulus ].
		rest := rest bitShift: -1.
		rest > 0 ifTrue: [ base := base * base \\ modulus ] ].
	^ result \\ modulus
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
	^ self error: 'no room to compute asFloat'
]

{ #category : #converting }
Integer >> asCharacter [
	^ Character value: self
]

{ #category : #coercing }
Integer >> adaptToInteger: anInteger andSend: aSelector [
	"Both are Integers, so the primitive has failed for want of room: for the answer in the heap, or for the
	copies that arithmetic makes of long numbers."
	^ self error: 'no room to compute ' , aSelector asString
]

{ #category : #coercing }
Integer >> adaptToFraction: aFraction andSend: aSelector [
	"aFraction aSelector self. A Fraction with denominator 1 does not exist in the canonical
	numeric domain, so the mixed operation is computed exactly by Fraction instead."
	^ aFraction performWithInteger: aSelector with: self
]

{ #category : #coercing }
Integer >> adaptToScaledDecimal: aScaledDecimal andSend: aSelector [
	"aScaledDecimal aSelector self: the receiver takes the ScaledDecimal's scale (D175)."
	^ aScaledDecimal perform: aSelector with: (self asScaledDecimal: aScaledDecimal scale)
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
	(magnitude > SmallInteger maxVal and: [ base isInteger and: [ base between: 2 and: 36 ] ]) ifTrue: [
		^ magnitude printPartsOn: aStream base: base ].
	digits := OrderedCollection new.
	[ magnitude > 0 ] whileTrue: [
		digits addFirst: (Character digitValue: magnitude \\ base).
		magnitude := magnitude // base ].
	digits do: [ :each | aStream nextPut: each ]
]

{ #category : #printing }
Integer >> printOn: aStream base: base digits: count [
	"The last count digits of the receiver, a natural number, with zeros before them where it has fewer."
	| digits var rest |
	digits := Array new: count.
	rest := self.
	count to: 1 by: -1 do: [ :index |
		digits at: index put: rest \\ base.
		rest := rest // base ].
	digits do: [ :each | aStream nextPut: (Character digitValue: each) ]
]

{ #category : #printing }
Integer >> printPartsOn: aStream base: base [
	"The digits of the receiver, a natural LargeInteger, in base, 36 at most. It is divided in two, and each
	part again, until every part is a SmallInteger with as many digits as Integer class >>
	digitsTogetherIn: says: a long number takes a few long divisions, and not one for each of its digits."
	| size powers var parts first |
	size := Integer digitsTogetherIn: base.
	powers := OrderedCollection with: (base raisedTo: size).
	[ self // powers last >= powers last ] whileTrue: [ powers add: powers last * powers last ].
	parts := Array with: self.
	powers reverseDo: [ :power | | halves |
		halves := Array new: parts size * 2.
		parts doWithIndex: [ :part :index | | high |
			high := part // power.
			halves at: index * 2 - 1 put: high.
			halves at: index * 2 put: part - (high * power) ].
		parts := halves ].
	first := parts findFirst: [ :each | each > 0 ].
	(parts at: first) printOn: aStream base: base.
	first + 1 to: parts size do: [ :index | (parts at: index) printOn: aStream base: base digits: size ]
]

{ #category : #printing }
Integer >> hex [
	^ self printString: 16
]

{ #category : #printing }
Integer >> printStringHex [
	"The receiver's digits in base 16, upper case, without a radix (Pharo's): 255 gives 'FF'."
	^ self printString: 16
]

{ #category : #printing }
Integer >> printStringRadix: base [
	"The receiver as a literal of the base: the sign, the radix, r and the digits (Pharo's;
	decision 2 of the library audit): 255 printStringRadix: 16 gives '16rFF', -255 '-16rFF'."
	| builder |
	builder := StringBuilder new.
	self printOn: builder base: base showRadix: true.
	^ builder contents
]

{ #category : #printing }
Integer >> printOn: aStream base: base showRadix: aBoolean [
	"The receiver's digits in base on aStream, after its sign and, when aBoolean, its radix and r."
	self negative ifTrue: [ aStream nextPut: $- ].
	aBoolean ifTrue: [ base printOn: aStream base: 10. aStream nextPut: $r ].
	self abs printOn: aStream base: base
]

{ #category : #printing }
Integer >> printPaddedWith: aCharacter to: anInteger [
	"The receiver's decimal digits padded on the left with aCharacter to anInteger characters,
	the sign first (Pharo's): 7 printPaddedWith: $0 to: 3 gives '007', -7 '-07'."
	| builder digits |
	digits := self abs printString.
	builder := StringBuilder new.
	self negative ifTrue: [ builder nextPut: $- ].
	anInteger - digits size - builder size timesRepeat: [ builder nextPut: aCharacter ].
	builder nextPutAll: digits.
	^ builder contents
]

{ #category : #accessing }
Integer >> numerator [
	"An Integer is its own numerator (ANSI §5.6.5.2)."
	^ self
]

{ #category : #accessing }
Integer >> denominator [
	"An Integer's denominator is 1 (ANSI §5.6.5.1)."
	^ 1
]

{ #category : #'random numbers' }
Integer >> atRandom [
	"An Integer from 1 to the receiver drawn from the current process's default generator (Random
	class >> default; Pharo's)."
	^ Random default nextInt: self
]

{ #category : #'random numbers' }
Integer >> atRandom: aRandom [
	"An Integer from 1 to the receiver drawn from aRandom (Pharo's)."
	^ aRandom nextInt: self
]

{ #category : #private }
Integer >> hasRoomForPower: anInteger [
	"The length of my power follows from the two numbers: it has at least as many bits as my magnitude has
	below its highest, anInteger times. So one that has no room is refused at once, and not after the hours
	that its squares take. Asked from a megabyte on, by a shift, which builds nothing that has no room.
	An answer, and not an Error of mine: what follows a send may be computed ahead of it, and the
	squares would be; what depends on an answer is not."
	| bits |
	self abs <= 1 ifTrue: [ ^ true ].
	bits := (self class == SmallInteger ifTrue: [ self abs highBit - 1 ] ifFalse: [ 61 ]) * anInteger.
	bits < 8388608 ifTrue: [ ^ true ].
	^ [ (1 bitShift: bits) > 0 ] on: Error do: [ :e | e return: false ]
]
