"I am the abstract superclass of the numeric representations SmallInteger, LargeInteger,
Fraction and Float. They form the baseline numeric domain, #numeric (spec §1.8.4), whose
contract is:

- Representations: an Integer has one representation; a Fraction is in lowest terms with a
  positive denominator, and Fraction numerator: 1 denominator: 1 is a Fraction of its own while
  arithmetic and Integer >> / answer an Integer when exact (§1.5); a Float is its binary64
  datum, every NaN the one canonical NaN.
- Equality is equality of exact mathematical value across representations: 1 = 1.0, (1/2) = 0.5,
  1 = (Fraction numerator: 1 denominator: 1), (2 raisedTo: 64) = (2 raisedTo: 64) asFloat, but
  (1/3) ~= (1/3) asFloat because the Float does not denote one third exactly, and 0.1 ~= (1/10).
  A Float denotes the dyadic rational it holds.
- Signed zero: 0.0 = -0.0 = 0 (same mathematical value); the sign is observable through ==,
  isNegativeZero and printing but not through equality, hashing or the order.
- NaN: every NaN is equal to every NaN and to nothing else, so = is reflexive (§1.5). Infinities
  are equal to the infinity of the same sign.
- Hashing: derived from the canonical exact value, so equal numbers of different
  representations hash alike; NaN and the two infinities hash from their kind.
- Representation identity (==, §1.1): 1 == 1.0 and 0.0 == -0.0 are false; 1 == 1, (1/2) ==
  (1/2) and Float nan == Float nan are true.
- Ordering (<, >, <=, >=, min:, max:) is one total order consistent with =: finite numbers by
  exact value, the infinities around them, every NaN above every other number. The IEEE relations
  — a comparison involving NaN false — are ieeeEquals:, ieeeLessThan: and ieeeLessOrEqual:, with
  isNaN, isInfinite and isNegativeZero (§1.5).

Admission of a representation to the domain is a privileged runtime operation; the corpus
cannot add one. Arithmetic, printing and conversion are ordinary replaceable methods. Mixed
arithmetic coerces through adaptToInteger:andSend:, adaptToFraction:andSend: and
adaptToFloat:andSend: (double dispatch from the failing primitive): Integer < Fraction < Float.
Mixed comparison does not coerce: the primitives compare exactly across representations."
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
	"Integer quotient, rounded toward negative infinity."
	^ (self / aNumber) floor
]

{ #category : #arithmetic }
Number >> \\ aNumber [
	"Modulo with the sign of the divisor: self - (self // aNumber * aNumber)."
	^ self - (self // aNumber * aNumber)
]

{ #category : #arithmetic }
Number >> quo: aNumber [
	"Integer quotient, rounded toward zero."
	^ (self / aNumber) truncated
]

{ #category : #arithmetic }
Number >> rem: aNumber [
	"Remainder with the sign of the receiver: self - ((self quo: aNumber) * aNumber)."
	^ self - ((self quo: aNumber) * aNumber)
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
Number >> isFloat [
	^ false
]

{ #category : #testing }
Number >> isFraction [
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
	^ self truncated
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
Number >> @ aNumber [
	^ self shouldNotImplement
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
