"I am the abstract superclass of the numeric representations SmallInteger, LargeInteger,
Fraction, ScaledDecimal and Float. They form the baseline numeric domain, #numeric (spec §1.8.4),
whose contract is:

- Representations: an Integer has one representation; a Fraction is in lowest terms with a
  positive denominator, and Fraction numerator: 1 denominator: 1 is a Fraction of its own while
  arithmetic and Integer >> / answer an Integer when exact (§1.5); a ScaledDecimal is an exact
  rational in lowest terms with its scale, which is no part of its value (the administrator's
  decision D175); a Float is its binary64 datum, every NaN the one canonical NaN.
- Equality is equality of exact mathematical value across representations: 1 = 1.0, (1/2) = 0.5,
  1 = (Fraction numerator: 1 denominator: 1), (2 raisedTo: 64) = (2 raisedTo: 64) asFloat, but
  (1/3) ~= (1/3) asFloat because the Float does not denote one third exactly, and 0.1 ~= (1/10).
  A Float denotes the dyadic rational it holds. A ScaledDecimal is equal to every number of its
  exact value whatever its scale: 0s2 = 0, 1.5s1 = (3/2) = 1.5 = 1.50s2.
- Signed zero: 0.0 = -0.0 = 0 (same mathematical value); the sign is observable through ==,
  isNegativeZero and printing but not through equality, hashing or the order.
- NaN: every NaN is equal to every NaN and to nothing else, so = is reflexive (§1.5). Infinities
  are equal to the infinity of the same sign.
- Hashing: derived from the canonical exact value, so equal numbers of different
  representations hash alike; NaN and the two infinities hash from their kind.
- Representation identity (==, §1.1): 1 == 1.0, 0.0 == -0.0, 1.5s1 == (3/2) and 1.5s1 ==
  1.50s2 are false; 1 == 1, (1/2) == (1/2), 1.5s1 == 1.5s1 and Float nan == Float nan are true.
- Ordering (<, >, <=, >=, min:, max:) is one total order consistent with =: finite numbers by
  exact value, the infinities around them, every NaN above every other number. The IEEE relations
  — a comparison involving NaN false — are ieeeEquals:, ieeeLessThan: and ieeeLessOrEqual:, with
  isNaN, isInfinite and isNegativeZero (§1.5).

Admission of a representation to the domain is a privileged runtime operation; the corpus
cannot add one. Arithmetic, printing and conversion are ordinary replaceable methods. Mixed
arithmetic coerces through adaptToInteger:andSend:, adaptToFraction:andSend:,
adaptToScaledDecimal:andSend: and adaptToFloat:andSend: (double dispatch from the failing
primitive): Integer < Fraction < ScaledDecimal < Float. Mixed comparison does not coerce: the
primitives compare exactly across representations."
Class {
	#name : #Number,
	#superclass : #Magnitude,
	#kind : #abstract,
	#category : 'Kernel-Numbers'
}

{ #category : #'instance creation' }
Number class >> new [
	^ self shouldNotImplement
]

{ #category : #arithmetic }
Number >> + aNumber [
	self subclassResponsibility
]

{ #category : #arithmetic }
Number >> - aNumber [
	self subclassResponsibility
]

{ #category : #arithmetic }
Number >> * aNumber [
	self subclassResponsibility
]

{ #category : #arithmetic }
Number >> / aNumber [
	self subclassResponsibility
]

{ #category : #arithmetic }
Number >> // aNumber [
	"Integer quotient, rounded toward negative infinity. A zero divisor signals ZeroDivide, a
	float zero too (ANSI §5.6.2.5; slice WS-L1a): the quotient of a Float by 0.0 is no integer."
	aNumber isZero ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ (self / aNumber) floor
]

{ #category : #arithmetic }
Number >> \\ aNumber [
	"Modulo with the sign of the divisor: self - (self // aNumber * aNumber). ZeroDivide for a
	zero divisor, a float zero too (ANSI §5.6.2.9)."
	aNumber isZero ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ self - (self // aNumber * aNumber)
]

{ #category : #arithmetic }
Number >> quo: aNumber [
	"Integer quotient, rounded toward zero. ZeroDivide for a zero divisor, a float zero too (ANSI
	§5.6.2.26)."
	aNumber isZero ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ (self / aNumber) truncated
]

{ #category : #arithmetic }
Number >> rem: aNumber [
	"Remainder with the sign of the receiver: self - ((self quo: aNumber) * aNumber). ZeroDivide
	for a zero divisor, a float zero too (ANSI §5.6.2.30)."
	aNumber isZero ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ self - ((self quo: aNumber) * aNumber)
]

{ #category : #arithmetic }
Number >> reciprocal [
	"1 divided by the receiver (ANSI §5.6.2.27): exact for an exact number, ZeroDivide for an
	exact zero; a Float's follows IEEE division, an infinity for a float zero."
	^ 1 / self
]

{ #category : #arithmetic }
Number >> ** aNumber [
	"The receiver raised to aNumber (Pharo's, raisedTo:)."
	^ self raisedTo: aNumber
]

{ #category : #arithmetic }
Number >> raisedToInteger: anInteger [
	"The receiver raised to the Integer anInteger (ANSI §5.6.2.24), exactly for an exact receiver,
	by repeated squaring; a negative exponent takes the reciprocal last."
	anInteger isInteger ifFalse: [ ^ InvalidArgument signal: 'raisedToInteger: needs an Integer' ].
	anInteger negative ifTrue: [ ^ 1 / (self raisedToPositiveInteger: anInteger negated) ].
	^ self raisedToPositiveInteger: anInteger
]

{ #category : #arithmetic }
Number >> abs [
	^ self negative ifTrue: [ self negated ] ifFalse: [ self ]
]

{ #category : #arithmetic }
Number >> negated [
	^ 0 - self
]

{ #category : #arithmetic }
Number >> squared [
	^ self * self
]

{ #category : #arithmetic }
Number >> sqrt [
	^ self asFloat sqrt
]

{ #category : #arithmetic }
Number >> raisedTo: aNumber [
	"Exact for an Integer exponent (repeated squaring, negative exponents give a Fraction);
	otherwise through exp and ln."
	aNumber isInteger ifFalse: [ ^ (self ln * aNumber) exp ].
	aNumber negative ifTrue: [ ^ 1 / (self raisedTo: aNumber negated) ].
	^ self raisedToPositiveInteger: aNumber
]

{ #category : #arithmetic }
Number >> raisedToPositiveInteger: anInteger [
	| var result var base var exponent |
	(self hasRoomForPower: anInteger) ifFalse: [ ^ self error: 'no room for the answer of raisedTo:' ].
	result := 1.
	base := self.
	exponent := anInteger.
	[ exponent > 0 ] whileTrue: [
		exponent odd ifTrue: [ result := result * base ].
		exponent := exponent bitShift: -1.
		exponent > 0 ifTrue: [ base := base * base ] ].
	^ result
]

{ #category : #'mathematical functions' }
Number >> ln [
	^ self asFloat ln
]

{ #category : #'mathematical functions' }
Number >> exp [
	^ self asFloat exp
]

{ #category : #'mathematical functions' }
Number >> log [
	"The decimal logarithm, as a Float (ANSI's log: 10, Pharo's log)."
	^ self asFloat log
]

{ #category : #'mathematical functions' }
Number >> log: aNumber [
	"The logarithm to the base aNumber, as a Float (ANSI §5.6.2.16): the natural logarithms'
	quotient, the decimal logarithm itself for the base 10."
	aNumber = 10 ifTrue: [ ^ self log ].
	^ self ln / aNumber ln
]

{ #category : #'mathematical functions' }
Number >> floorLog: radix [
	"The largest Integer n with radix ** n <= self (ANSI §5.6.2.14), exactly for an Integer radix
	above 1 and a positive receiver, a Float taken at the exact value it denotes: an estimate from
	the bit lengths, corrected against exact powers. Otherwise (log: radix) floor."
	| var n exact |
	(radix isInteger and: [ radix > 1 and: [ self > 0 and: [ self isNaN not and: [ self isInfinite not ] ] ] ])
		ifFalse: [ ^ (self log: radix) floor ].
	exact := self asFraction.
	n := ((exact numerator highBit - exact denominator highBit) * (2 ln / radix ln)) floor.
	[ (radix raisedTo: n) > exact ] whileTrue: [ n := n - 1 ].
	[ (radix raisedTo: n + 1) <= exact ] whileTrue: [ n := n + 1 ].
	^ n
]

{ #category : #'mathematical functions' }
Number >> degreesToRadians [
	"The receiver, an angle in degrees, in radians, as a Float."
	^ self asFloat degreesToRadians
]

{ #category : #'mathematical functions' }
Number >> radiansToDegrees [
	"The receiver, an angle in radians, in degrees, as a Float."
	^ self asFloat radiansToDegrees
]

{ #category : #comparing }
Number >> ieeeEquals: aNumber [
	"The IEEE 754 equality relation (§1.5): NaN is unequal to everything, 0.0 and -0.0 are
	equal. This is a separate protocol and does not obey the value-equality laws."
	^ aNumber isNumber and: [ self asFloat ieeeEquals: aNumber asFloat ]
]

{ #category : #comparing }
Number >> ieeeLessThan: aNumber [
	"The IEEE 754 relation < over the nearest Floats (§1.5): false when a NaN is involved. A
	separate protocol from <, which is the domain's total order."
	^ self asFloat ieeeLessThan: aNumber asFloat
]

{ #category : #comparing }
Number >> ieeeLessOrEqual: aNumber [
	"The IEEE 754 relation <= over the nearest Floats (§1.5): false when a NaN is involved."
	^ self asFloat ieeeLessOrEqual: aNumber asFloat
]

{ #category : #testing }
Number >> isNumber [
	^ true
]

{ #category : #testing }
Number >> isZero [
	^ self = 0
]

{ #category : #testing }
Number >> negative [
	^ self < 0
]

{ #category : #testing }
Number >> positive [
	^ self >= 0
]

{ #category : #testing }
Number >> strictlyPositive [
	^ self > 0
]

{ #category : #testing }
Number >> even [
	^ self truncated even
]

{ #category : #testing }
Number >> odd [
	^ self even not
]

{ #category : #testing }
Number >> isFraction [
	^ false
]

{ #category : #testing }
Number >> isScaledDecimal [
	^ false
]

{ #category : #testing }
Number >> isNaN [
	^ false
]

{ #category : #testing }
Number >> isInfinite [
	^ false
]

{ #category : #testing }
Number >> isNegativeZero [
	"Only a Float can be negative zero (§1.5)."
	^ false
]

{ #category : #accessing }
Number >> sign [
	self > 0 ifTrue: [ ^ 1 ].
	self < 0 ifTrue: [ ^ -1 ].
	^ 0
]

{ #category : #truncation }
Number >> truncated [
	self subclassResponsibility
]

{ #category : #truncation }
Number >> rounded [
	^ (self + (self sign / 2)) truncated
]

{ #category : #truncation }
Number >> floor [
	| truncated |
	truncated := self truncated.
	^ (self < truncated) ifTrue: [ truncated - 1 ] ifFalse: [ truncated ]
]

{ #category : #truncation }
Number >> ceiling [
	| truncated |
	truncated := self truncated.
	^ (self > truncated) ifTrue: [ truncated + 1 ] ifFalse: [ truncated ]
]

{ #category : #truncation }
Number >> fractionPart [
	^ self - self integerPart
]

{ #category : #truncation }
Number >> integerPart [
	"The receiver truncated toward zero, of the receiver's kind (ANSI §5.6.2.15): an Integer for
	an exact number, a Float for a Float (Float >> integerPart)."
	^ self truncated
]

{ #category : #truncation }
Number >> roundTo: aNumber [
	"The multiple of aNumber nearest to the receiver, a half away from zero (ANSI §5.6.2.28)."
	^ (self / aNumber) rounded * aNumber
]

{ #category : #truncation }
Number >> truncateTo: aNumber [
	"The multiple of aNumber nearest to the receiver toward zero (ANSI §5.6.2.33)."
	^ (self quo: aNumber) * aNumber
]

{ #category : #converting }
Number >> asInteger [
	^ self truncated
]

{ #category : #converting }
Number >> asFloat [
	self subclassResponsibility
]

{ #category : #converting }
Number >> asNumber [
	^ self
]

{ #category : #converting }
Number >> asFloatD [
	"ANSI's double precision (§5.6.2.4): binary64, the one Float."
	^ self asFloat
]

{ #category : #converting }
Number >> asFloatE [
	"ANSI's single precision (§5.6.2.4): binary64 too, which has at least its precision."
	^ self asFloat
]

{ #category : #converting }
Number >> asFloatQ [
	"ANSI's extended precision (§5.6.2.4): binary64, the widest Float there is."
	^ self asFloat
]

{ #category : #converting }
Number >> asFraction [
	"The exact number the receiver denotes as a Fraction or an Integer (ANSI §5.6.2.4): an exact
	number answers itself, a Float the dyadic rational it holds (Float >> asFraction)."
	^ self
]

{ #category : #converting }
Number >> asScaledDecimal: scale [
	"The ScaledDecimal of the receiver's exact value with the fractional precision scale, an
	Integer from 0 to ScaledDecimal maxScale (ANSI §5.6.2.4; D175): 3 asScaledDecimal: 2 prints
	'3.00s2'. The
	value is kept, not rounded, as Pharo's and VisualWorks' do: (1/3) asScaledDecimal: 2 prints
	'0.33s2' and is still one third, and a Float gives the dyadic rational it holds. ANSI's
	answer minimizes the difference at the scale instead; (x roundTo: 1/100) asScaledDecimal: 2
	is that."
	| exact |
	exact := self asFraction.
	^ ScaledDecimal numerator: exact numerator denominator: exact denominator scale: scale
]

{ #category : #converting }
Number >> @ aNumber [
	"The Point with the receiver as x and aNumber as y (Pharo's, decision 7 of the library audit)."
	^ Point x: self y: aNumber
]

{ #category : #converting }
Number >> asPoint [
	"The Point with the receiver as both coordinates: what Point's arithmetic combines a scalar as."
	^ Point x: self y: self
]

{ #category : #coercing }
Number >> adaptToInteger: anInteger andSend: aSelector [
	"anInteger aSelector self failed because the receiver is not an Integer; coerce."
	self subclassResponsibility
]

{ #category : #coercing }
Number >> adaptToFraction: aFraction andSend: aSelector [
	self subclassResponsibility
]

{ #category : #coercing }
Number >> adaptToScaledDecimal: aScaledDecimal andSend: aSelector [
	"aScaledDecimal aSelector self failed because the receiver is no ScaledDecimal; coerce."
	self subclassResponsibility
]

{ #category : #coercing }
Number >> adaptToFloat: aFloat andSend: aSelector [
	^ aFloat perform: aSelector with: self asFloat
]

{ #category : #intervals }
Number >> to: stop [
	^ Interval from: self to: stop by: 1
]

{ #category : #intervals }
Number >> to: stop by: step [
	^ Interval from: self to: stop by: step
]

{ #category : #intervals }
Number >> to: stop do: aBlock [
	"Evaluate aBlock for each number from the receiver to stop in steps of 1. The compiler
	inlines this form for a literal block; the method serves non-literal blocks."
	| var index |
	index := self.
	[ index <= stop ] whileTrue: [
		aBlock value: index.
		index := index + 1 ]
]

{ #category : #intervals }
Number >> to: stop by: step do: aBlock [
	"Evaluate aBlock for each number from the receiver to stop in steps of step, which may be negative.
	The compiler inlines this form for a literal step and a literal block; the method serves the others."
	| var index |
	step isZero ifTrue: [ ^ self error: 'step must not be zero' ].
	index := self.
	step > 0
		ifTrue: [ [ index <= stop ] whileTrue: [ aBlock value: index. index := index + step ] ]
		ifFalse: [ [ index >= stop ] whileTrue: [ aBlock value: index. index := index + step ] ]
]

{ #category : #printing }
Number >> printOn: aStream [
	self printOn: aStream base: 10
]

{ #category : #printing }
Number >> printOn: aStream base: anInteger [
	self subclassResponsibility
]

{ #category : #printing }
Number >> printString: base [
	| builder |
	builder := StringBuilder new.
	self printOn: builder base: base.
	^ builder contents
]

{ #category : #printing }
Number >> printStringBase: base [
	^ self printString: base
]

{ #category : #printing }
Number >> printShowingDecimalPlaces: placesDesired [
	"The receiver in decimal with exactly placesDesired digits after the point, rounded a half
	away from zero from the exact value (a Float's the dyadic rational it holds): 3.14159 gives
	'3.14', 2 gives '2.00', 2.5 printShowingDecimalPlaces: 0 '3' (Pharo's). A Float's infinities
	and NaN print as printString does."
	| builder digits scaled |
	(self isNaN or: [ self isInfinite ]) ifTrue: [ ^ self printString ].
	scaled := (self asFraction * (10 raisedTo: placesDesired)) rounded.
	builder := StringBuilder new.
	scaled negative ifTrue: [ builder nextPut: $- ].
	digits := scaled abs printString.
	placesDesired > 0 ifFalse: [ ^ (builder nextPutAll: digits; yourself) contents ].
	digits size <= placesDesired ifTrue: [
		builder nextPut: $0.
		builder nextPut: $..
		placesDesired - digits size timesRepeat: [ builder nextPut: $0 ].
		^ (builder nextPutAll: digits; yourself) contents ].
	builder nextPutAll: (digits copyFrom: 1 to: digits size - placesDesired).
	builder nextPut: $..
	builder nextPutAll: (digits copyFrom: digits size - placesDesired + 1 to: digits size).
	^ builder contents
]

{ #category : #private }
Number >> hasRoomForPower: anInteger [
	"Whether the heap can have room for my power. A Float's is as long as I am."
	^ true
]
