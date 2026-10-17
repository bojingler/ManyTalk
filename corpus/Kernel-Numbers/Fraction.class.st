"I am an exact rational number with an Integer numerator and a positive Integer denominator
greater than 1, in lowest terms. The class-side constructor numerator:denominator: reduces,
normalises the sign and answers an Integer when the division is exact, so a completed Fraction
is always canonical: the #numeric domain compares and hashes it by exact value (spec §1.8),
and (1/2) = 0.5 while (1/3) ~= (1/3) asFloat. The two fields are my representation; the
runtime, not the field list, defines my equality."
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
	"The canonical rational n/d: an Integer when exact, otherwise a reduced Fraction with a
	positive denominator."
	| gcd var num var den |
	d isZero ifTrue: [ ^ (ZeroDivide dividend: n) signal ].
	gcd := n gcd: d.
	num := n // gcd.
	den := d // gcd.
	den < 0 ifTrue: [ num := num negated. den := den negated ].
	den = 1 ifTrue: [ ^ num ].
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
	^ Fraction
		numerator: numerator * aNumber denominator + (aNumber numerator * denominator)
		denominator: denominator * aNumber denominator
]

{ #category : #arithmetic }
Fraction >> - aNumber [
	aNumber isFraction ifFalse: [ ^ aNumber adaptToFraction: self andSend: #- ].
	^ Fraction
		numerator: numerator * aNumber denominator - (aNumber numerator * denominator)
		denominator: denominator * aNumber denominator
]

{ #category : #arithmetic }
Fraction >> * aNumber [
	aNumber isFraction ifFalse: [ ^ aNumber adaptToFraction: self andSend: #* ].
	^ Fraction
		numerator: numerator * aNumber numerator
		denominator: denominator * aNumber denominator
]

{ #category : #arithmetic }
Fraction >> / aNumber [
	aNumber isFraction ifFalse: [ ^ aNumber adaptToFraction: self andSend: #/ ].
	^ Fraction
		numerator: numerator * aNumber denominator
		denominator: denominator * aNumber numerator
]

{ #category : #arithmetic }
Fraction >> negated [
	^ Fraction numerator: numerator negated denominator: denominator
]

{ #category : #arithmetic }
Fraction >> reciprocal [
	^ Fraction numerator: denominator denominator: numerator
]

{ #category : #comparing }
Fraction >> < aNumber [
	aNumber isFraction ifFalse: [ ^ aNumber adaptToFraction: self andSend: #< ].
	^ numerator * aNumber denominator < (aNumber numerator * denominator)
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
	"The nearest Float, computed by Integer division scaled to the Float precision so that
	large operands do not overflow prematurely."
	^ numerator asFloat / denominator asFloat
]

{ #category : #coercing }
Fraction >> adaptToInteger: anInteger andSend: aSelector [
	"anInteger aSelector self, computed exactly: scaling anInteger by the denominator keeps every
	operation in Integer arithmetic (a denominator-1 Fraction would normalise back to the Integer
	and loop)."
	| scaled |
	scaled := anInteger * denominator.
	aSelector = #+ ifTrue: [ ^ Fraction numerator: scaled + numerator denominator: denominator ].
	aSelector = #- ifTrue: [ ^ Fraction numerator: scaled - numerator denominator: denominator ].
	aSelector = #* ifTrue: [ ^ Fraction numerator: anInteger * numerator denominator: denominator ].
	aSelector = #/ ifTrue: [ ^ Fraction numerator: scaled denominator: numerator ].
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
	aSelector = #+ ifTrue: [ ^ Fraction numerator: numerator + scaled denominator: denominator ].
	aSelector = #- ifTrue: [ ^ Fraction numerator: numerator - scaled denominator: denominator ].
	aSelector = #* ifTrue: [ ^ Fraction numerator: numerator * anInteger denominator: denominator ].
	aSelector = #/ ifTrue: [ ^ Fraction numerator: numerator denominator: scaled ].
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

{ #category : #printing }
Fraction >> printOn: aStream base: base [
	aStream nextPut: $(.
	numerator printOn: aStream base: base.
	aStream nextPut: $/.
	denominator printOn: aStream base: base.
	aStream nextPut: $)
]
