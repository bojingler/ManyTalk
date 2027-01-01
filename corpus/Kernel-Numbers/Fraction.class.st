"I am an exact rational number with an Integer numerator and a positive Integer denominator,
in lowest terms. The class-side constructor numerator:denominator: reduces and normalises the
sign, and keeps a denominator of 1 as a representation of its own: Fraction numerator: 1
denominator: 1 is a Fraction, equal and equally hashed to 1 but not == to it, and its class,
isInteger and printString stay a Fraction's (spec §1.5, §1.8.4). Arithmetic, and Integer >> /,
answer the canonical rational instead: an Integer when the result is exact (reduced). The #numeric
domain compares, hashes and orders me by exact value: (1/2) = 0.5, (1/3) ~= (1/3) asFloat and
(1/3) > (1/3) asFloat. The two fields are my representation; the runtime, not the field list,
defines my equality."
Class {
	#name : #Fraction,
	#superclass : #Number,
	#kind : #value,
	#domain : #numeric,
	#fields : [ #numerator, #denominator ],
	#category : 'Kernel-Numbers'
}

{ #category : #'instance creation' }
Fraction class >> numerator: n denominator: d [
	"The Fraction n/d in lowest terms with a positive denominator; a denominator of 1 stays a
	Fraction (§1.5). Integer >> / and the arithmetic answer the canonical rational through
	reduced."
	| gcd var num var den |
	d isZero ifTrue: [ ^ (ZeroDivide dividend: n) signal ].
	gcd := n gcd: d.
	num := n // gcd.
	den := d // gcd.
	den < 0 ifTrue: [ num := num negated. den := den negated ].
	^ self basicNew setNumerator: num denominator: den; complete
]

{ #category : #accessing }
Fraction >> numerator [
	^ numerator
]

{ #category : #accessing }
Fraction >> denominator [
	^ denominator
]

{ #category : #initialization }
Fraction >> setNumerator: n denominator: d [
	numerator := n.
	denominator := d
]

{ #category : #arithmetic }
Fraction >> + aNumber [
	aNumber isFraction ifFalse: [ ^ aNumber adaptToFraction: self andSend: #+ ].
	^ (Fraction
		numerator: numerator * aNumber denominator + (aNumber numerator * denominator)
		denominator: denominator * aNumber denominator) reduced
]

{ #category : #arithmetic }
Fraction >> - aNumber [
	aNumber isFraction ifFalse: [ ^ aNumber adaptToFraction: self andSend: #- ].
	^ (Fraction
		numerator: numerator * aNumber denominator - (aNumber numerator * denominator)
		denominator: denominator * aNumber denominator) reduced
]

{ #category : #arithmetic }
Fraction >> * aNumber [
	aNumber isFraction ifFalse: [ ^ aNumber adaptToFraction: self andSend: #* ].
	^ (Fraction
		numerator: numerator * aNumber numerator
		denominator: denominator * aNumber denominator) reduced
]

{ #category : #arithmetic }
Fraction >> / aNumber [
	"The exact quotient, an Integer where it is one; ZeroDivide for a zero divisor, whose resumption
	value is that of the division."
	aNumber isFraction ifFalse: [ ^ aNumber adaptToFraction: self andSend: #/ ].
	aNumber isZero ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
	^ (Fraction
		numerator: numerator * aNumber denominator
		denominator: denominator * aNumber numerator) reduced
]

{ #category : #arithmetic }
Fraction >> negated [
	^ (Fraction numerator: numerator negated denominator: denominator) reduced
]

{ #category : #arithmetic }
Fraction >> reciprocal [
	self isZero ifTrue: [ ^ (ZeroDivide dividend: 1) signal ].
	^ (Fraction numerator: denominator denominator: numerator) reduced
]

{ #category : #converting }
Fraction >> reduced [
	"The canonical rational I denote: the Integer when my denominator is 1, otherwise myself.
	Arithmetic answers it (§1.5)."
	^ denominator = 1 ifTrue: [ numerator ] ifFalse: [ self ]
]

{ #category : #comparing }
Fraction >> < aNumber [
	"The total order of the numeric domain against any number (§1.8.4)."
	<primitive: #numberCompare>
	^ aNumber adaptToFraction: self andSend: #<
]

{ #category : #comparing }
Fraction >> > aNumber [
	<primitive: #numberCompare>
	^ aNumber adaptToFraction: self andSend: #>
]

{ #category : #comparing }
Fraction >> <= aNumber [
	<primitive: #numberCompare>
	^ aNumber adaptToFraction: self andSend: #<=
]

{ #category : #comparing }
Fraction >> >= aNumber [
	<primitive: #numberCompare>
	^ aNumber adaptToFraction: self andSend: #>=
]

{ #category : #testing }
Fraction >> isFraction [
	^ true
]

{ #category : #truncation }
Fraction >> truncated [
	^ numerator quo: denominator
]

{ #category : #converting }
Fraction >> asFloat [
	"The nearest Float to my exact value (round to nearest even), rounded once, however large my
	numerator and denominator are; infinity when the value is out of range. The primitive fails for
	storage not completed yet and for an instance of a subclass, no numbers of the domain (§1.7.2):
	their parts make the Fraction that answers. For any other it fails for want of room alone."
	<primitive: #numberAsFloat>
	(self class == Fraction and: [ self isCompleted ]) ifTrue: [ ^ self error: 'no room to compute asFloat' ].
	^ (Fraction numerator: numerator denominator: denominator) asFloat
]

{ #category : #coercing }
Fraction >> adaptToInteger: anInteger andSend: aSelector [
	"anInteger aSelector self, computed exactly: scaling anInteger by the denominator keeps every
	operation in Integer arithmetic (a denominator-1 Fraction would normalise back to the Integer
	and loop)."
	| scaled |
	scaled := anInteger * denominator.
	aSelector = #+ ifTrue: [ ^ (Fraction numerator: scaled + numerator denominator: denominator) reduced ].
	aSelector = #- ifTrue: [ ^ (Fraction numerator: scaled - numerator denominator: denominator) reduced ].
	aSelector = #* ifTrue: [ ^ (Fraction numerator: anInteger * numerator denominator: denominator) reduced ].
	aSelector = #/ ifTrue: [
		self isZero ifTrue: [ ^ (ZeroDivide dividend: anInteger) signal ].
		^ (Fraction numerator: scaled denominator: numerator) reduced ].
	aSelector = #< ifTrue: [ ^ scaled < numerator ].
	aSelector = #> ifTrue: [ ^ scaled > numerator ].
	aSelector = #<= ifTrue: [ ^ scaled <= numerator ].
	aSelector = #>= ifTrue: [ ^ scaled >= numerator ].
	aSelector = #// ifTrue: [ ^ scaled // numerator ].
	aSelector = #\\ ifTrue: [ ^ anInteger - (anInteger // self * self) ].
	^ self error: 'unsupported mixed Integer/Fraction operation ' , aSelector printString
]

{ #category : #coercing }
Fraction >> performWithInteger: aSelector with: anInteger [
	"self aSelector anInteger, computed exactly (see adaptToInteger:andSend:)."
	| scaled |
	scaled := anInteger * denominator.
	aSelector = #+ ifTrue: [ ^ (Fraction numerator: numerator + scaled denominator: denominator) reduced ].
	aSelector = #- ifTrue: [ ^ (Fraction numerator: numerator - scaled denominator: denominator) reduced ].
	aSelector = #* ifTrue: [ ^ (Fraction numerator: numerator * anInteger denominator: denominator) reduced ].
	aSelector = #/ ifTrue: [
		anInteger isZero ifTrue: [ ^ (ZeroDivide dividend: self) signal ].
		^ (Fraction numerator: numerator denominator: scaled) reduced ].
	aSelector = #< ifTrue: [ ^ numerator < scaled ].
	aSelector = #> ifTrue: [ ^ numerator > scaled ].
	aSelector = #<= ifTrue: [ ^ numerator <= scaled ].
	aSelector = #>= ifTrue: [ ^ numerator >= scaled ].
	aSelector = #// ifTrue: [ ^ numerator // scaled ].
	aSelector = #\\ ifTrue: [ ^ self - (self // anInteger * anInteger) ].
	^ self error: 'unsupported mixed Fraction/Integer operation ' , aSelector printString
]

{ #category : #coercing }
Fraction >> adaptToFraction: aFraction andSend: aSelector [
	^ self error: 'fraction coercion failed for ', aSelector printString
]

{ #category : #coercing }
Fraction >> adaptToScaledDecimal: aScaledDecimal andSend: aSelector [
	"aScaledDecimal aSelector self: the receiver takes the ScaledDecimal's scale (D175)."
	^ aScaledDecimal perform: aSelector with: (self asScaledDecimal: aScaledDecimal scale)
]

{ #category : #printing }
Fraction >> printOn: aStream base: base [
	aStream nextPut: $(.
	numerator printOn: aStream base: base.
	aStream nextPut: $/.
	denominator printOn: aStream base: base.
	aStream nextPut: $)
]

{ #category : #private }
Fraction >> hasRoomForPower: anInteger [
	^ (numerator abs max: denominator) hasRoomForPower: anInteger
]
