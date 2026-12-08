"I am an exact decimal number with a scale (ANSI's <scaledDecimal>, which conforms to
<number>): an exact rational in lowest terms with a positive denominator, held as my numerator
and denominator, together with my scale, a non-negative SmallInteger counting the fraction
digits I print. The literal 1.50s2 is the value 3/2 with the scale 2; 3s is 3 with the scale 0;
1.234s2 keeps its three digits and has the scale 3 (ANSI §3.4.6.1: the greater of the two).

I belong to the baseline numeric domain #numeric (spec §1.8.4; the administrator's decision
D175): equality, hashing and the order are those of my exact value, whatever my scale. 0s2 = 0,
1.5s1 = (3/2), 1.5s1 = 1.5 and 1.5s1 = 1.50s2 are true with equal hashes, so a Set given 0, 0s2
and 0.0 holds one member; 1.5s1 < 2 and the order is total across all four kinds. The scale
belongs to my representation, not to my value: 1.5s1 == (3/2) and 1.5s1 == 1.50s2 are false,
and my class and printString stay mine (1.5s1 printString is '1.5s1'). The three fields are my
representation; the runtime, not the field list, defines my equality, and it checks them when I
am completed.

Arithmetic stays exact. With another ScaledDecimal the result's scale is the larger of the two;
an Integer or a Fraction takes my scale (1.5s1 + 1 is 2.5s1, (1/3) + 1s2 is 4/3 with the scale
2); a Float makes the result a Float. Division by an exact zero signals ZeroDivide. truncated,
rounded, floor and ceiling answer Integers; roundTo: and truncateTo: a multiple of the argument.
asScaledDecimal: keeps the exact value of its receiver and gives it a scale. Printing shows my
value rounded a half away from zero to my scale, then s and the scale, in base 10 only: a value
with more digits than its scale, such as 1s2 / 3, does not read back from its printString."
Class {
	#name : #ScaledDecimal,
	#superclass : #Number,
	#kind : #value,
	#domain : #numeric,
	#fields : [ #numerator, #denominator, #scale ],
	#category : 'Kernel-Numbers'
}

{ #category : #'instance creation' }
ScaledDecimal class >> numerator: n denominator: d scale: s [
	"The ScaledDecimal n/d, reduced to lowest terms with a positive denominator, with the scale
	s, a non-negative SmallInteger."
	| gcd var num var den |
	(s isInteger and: [ s >= 0 and: [ s <= SmallInteger maxVal ] ])
		ifFalse: [ ^ InvalidArgument signal: 'a scale is a non-negative SmallInteger' ].
	(n isInteger and: [ d isInteger ])
		ifFalse: [ ^ InvalidArgument signal: 'a ScaledDecimal has an Integer numerator and denominator' ].
	d isZero ifTrue: [ ^ (ZeroDivide dividend: n) signal ].
	gcd := n gcd: d.
	num := n // gcd.
	den := d // gcd.
	den < 0 ifTrue: [ num := num negated. den := den negated ].
	^ self basicNew setNumerator: num denominator: den scale: s; complete
]

{ #category : #accessing }
ScaledDecimal >> numerator [
	^ numerator
]

{ #category : #accessing }
ScaledDecimal >> denominator [
	^ denominator
]

{ #category : #accessing }
ScaledDecimal >> scale [
	"The number of fraction digits I print (ANSI §5.6.4.1)."
	^ scale
]

{ #category : #initialization }
ScaledDecimal >> setNumerator: n denominator: d scale: s [
	numerator := n.
	denominator := d.
	scale := s
]

{ #category : #arithmetic }
ScaledDecimal >> + aNumber [
	aNumber isScaledDecimal ifFalse: [ ^ aNumber adaptToScaledDecimal: self andSend: #+ ].
	^ self asFraction + aNumber asFraction asScaledDecimal: (scale max: aNumber scale)
]

{ #category : #arithmetic }
ScaledDecimal >> - aNumber [
	aNumber isScaledDecimal ifFalse: [ ^ aNumber adaptToScaledDecimal: self andSend: #- ].
	^ self asFraction - aNumber asFraction asScaledDecimal: (scale max: aNumber scale)
]

{ #category : #arithmetic }
ScaledDecimal >> * aNumber [
	"The exact product with the larger scale (Pharo's sums the scales)."
	aNumber isScaledDecimal ifFalse: [ ^ aNumber adaptToScaledDecimal: self andSend: #* ].
	^ self asFraction * aNumber asFraction asScaledDecimal: (scale max: aNumber scale)
]

{ #category : #arithmetic }
ScaledDecimal >> / aNumber [
	"The exact quotient with the larger scale; ZeroDivide for a zero divisor."
	aNumber isScaledDecimal ifFalse: [ ^ aNumber adaptToScaledDecimal: self andSend: #/ ].
	aNumber isZero ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ self asFraction / aNumber asFraction asScaledDecimal: (scale max: aNumber scale)
]

{ #category : #arithmetic }
ScaledDecimal >> raisedTo: aNumber [
	"The power, kept a ScaledDecimal with my scale when it is exact (an Integer exponent), a
	Float otherwise."
	| power |
	power := super raisedTo: aNumber.
	^ (power isInteger or: [ power isFraction ])
		ifTrue: [ power asScaledDecimal: scale ]
		ifFalse: [ power ]
]

{ #category : #comparing }
ScaledDecimal >> < aNumber [
	"The total order of the numeric domain against any number (§1.8.4)."
	<primitive: #numberCompare>
	^ aNumber adaptToScaledDecimal: self andSend: #<
]

{ #category : #comparing }
ScaledDecimal >> > aNumber [
	<primitive: #numberCompare>
	^ aNumber adaptToScaledDecimal: self andSend: #>
]

{ #category : #comparing }
ScaledDecimal >> <= aNumber [
	<primitive: #numberCompare>
	^ aNumber adaptToScaledDecimal: self andSend: #<=
]

{ #category : #comparing }
ScaledDecimal >> >= aNumber [
	<primitive: #numberCompare>
	^ aNumber adaptToScaledDecimal: self andSend: #>=
]

{ #category : #testing }
ScaledDecimal >> isScaledDecimal [
	^ true
]

{ #category : #truncation }
ScaledDecimal >> truncated [
	^ numerator quo: denominator
]

{ #category : #converting }
ScaledDecimal >> asFraction [
	"The exact rational I denote, a Fraction or an Integer (ANSI §5.6.2.4)."
	^ numerator / denominator
]

{ #category : #converting }
ScaledDecimal >> asFloat [
	^ self asFraction asFloat
]

{ #category : #converting }
ScaledDecimal >> asScaledDecimal: anInteger [
	"My value with the scale anInteger."
	^ ScaledDecimal numerator: numerator denominator: denominator scale: anInteger
]

{ #category : #coercing }
ScaledDecimal >> adaptToInteger: anInteger andSend: aSelector [
	"anInteger aSelector self: the Integer takes my scale."
	^ (anInteger asScaledDecimal: scale) perform: aSelector with: self
]

{ #category : #coercing }
ScaledDecimal >> adaptToFraction: aFraction andSend: aSelector [
	"aFraction aSelector self: the Fraction takes my scale."
	^ (aFraction asScaledDecimal: scale) perform: aSelector with: self
]

{ #category : #coercing }
ScaledDecimal >> adaptToScaledDecimal: aScaledDecimal andSend: aSelector [
	^ self error: 'scaled decimal coercion failed for ', aSelector printString
]

{ #category : #printing }
ScaledDecimal >> printOn: aStream base: base [
	"My value rounded a half away from zero to my scale, s and the scale: 1.50s2, -3.25s2, 3s0.
	Base 10 only."
	base = 10 ifFalse: [ ^ self error: 'ScaledDecimals print in base 10 only' ].
	aStream nextPutAll: (self printShowingDecimalPlaces: scale).
	aStream nextPut: $s.
	scale printOn: aStream base: 10
]
