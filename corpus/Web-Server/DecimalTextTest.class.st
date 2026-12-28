"The Float that a decimal number's text denotes, however long the text is, for each of the readers: a JSON number,
String >> asNumber and a numeric literal (NumberParts). It is the nearest one, a point half way between two
goes to the even one, and the first digits decide it (NumberParts class >> floatOfDigits:at:scale:)."
Class {
	#name : #DecimalTextTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #running }
DecimalTextTest >> zeros: count [
	^ String new: count withAll: $0
]

{ #category : #running }
DecimalTextTest >> assertText: aString equals: aFloat [
	"aString is a number with a point, which both readers take for a Float."
	{ Json parse: aString. (NumberParts parse: aString) floatValue } do: [ :read |
		self assert: read class == Float.
		self assert: aFloat equals: read ]
]

{ #category : #running }
DecimalTextTest >> assertDigits: aNatural scale: scale equals: aFloat [
	"aNatural times 10 raisedTo: scale, a negative one, written without an exponent."
	| written digits whole |
	written := aNatural printString.
	digits := (self zeros: (scale negated + 1 - written size max: 0)) , written.
	whole := digits size + scale.
	self
		assertText: (digits copyFrom: 1 to: whole) , '.' , (digits copyFrom: whole + 1 to: digits size)
		equals: aFloat
]

{ #category : #running }
DecimalTextTest >> assertHalfWay: odd over: power below: below above: above [
	"odd / (2 raisedTo: power) is the point half way between below and above. It goes to the even one. With a one
	more or less at any place of its digits, or far behind them, it goes to that side. The digits may also stand
	before the point, with an exponent, and have zeros after them."
	| digits size even |
	digits := odd * (5 raisedTo: power).
	size := digits printString size.
	even := odd // 2 \\ 2 = 0 ifTrue: [ below ] ifFalse: [ above ].
	self assertDigits: digits scale: power negated equals: even.
	{ 1 -> above. -1 -> below. 0 -> even } do: [ :each | | text |
		text := (digits + each key) printString.
		self assertText: text , '.0e-' , power printString equals: each value.
		self assertText: text , (self zeros: 1000) , '.000e-' , (power + 1000) printString equals: each value ].
	{ 767. size. 800. 801. 5000 } do: [ :place | | behind before |
		behind := place - size max: 0.
		before := size - place max: 0.
		{ 1 -> above. -1 -> below } do: [ :each |
			self
				assertDigits: digits * (10 raisedTo: behind) + (each key * (10 raisedTo: before))
				scale: power negated - behind
				equals: each value ] ]
]

{ #category : #tests }
DecimalTextTest >> testAPointHalfWayToTheSmallestFloat [
	self assertHalfWay: 1 over: 1075 below: 0.0 above: 5.0e-324
]

{ #category : #tests }
DecimalTextTest >> testAPointHalfWayBetweenSubnormalFloats [
	self assertHalfWay: 3 over: 1075 below: 5.0e-324 above: 1.0e-323.
	self
		assertHalfWay: (1 bitShift: 53) - 1
		over: 1075
		below: 2.225073858507201e-308
		above: 2.2250738585072014e-308
]

{ #category : #tests }
DecimalTextTest >> testThePointHalfWayWithTheMostDigits [
	"It lies between the greatest numbers that are as fine as the subnormal ones."
	| odd |
	odd := (1 bitShift: 54) - 1.
	self assert: 768 equals: (odd * (5 raisedTo: 1075)) printString size.
	self assertHalfWay: odd over: 1075 below: 4.4501477170144023e-308 above: 4.450147717014403e-308
]

{ #category : #tests }
DecimalTextTest >> testAPointHalfWayBetweenTwoFloatsNearOne [
	| next |
	next := 1.0 + Float epsilon.
	self assertHalfWay: (1 bitShift: 53) + 1 over: 53 below: 1.0 above: next.
	self assertHalfWay: (1 bitShift: 53) + 3 over: 53 below: next above: next + Float epsilon
]

{ #category : #tests }
DecimalTextTest >> testTheSignAndTheOtherWaysToRead [
	"asNumber reads as NumberParts does, and so does a source text."
	| digits |
	digits := String new: 900 withAll: $7.
	{ '0.' , digits -> 0.7777777777777778. digits , '.' , digits , 'e-899' -> 7.777777777777778. '0.' , (self zeros: 900) , '0' -> 0.0 }
		do: [ :each | | negative |
			self assert: each value equals: each key asNumber.
			self assert: each value equals: (Compiler evaluate: each key).
			self deny: (Json parse: each key) isNegativeZero.
			negative := '-' , each key.
			{ Json parse: negative. negative asNumber. Compiler evaluate: negative } do: [ :read |
				self assert: each value negated equals: read.
				self assert: each value isZero equals: read isNegativeZero ] ]
]

{ #category : #tests }
DecimalTextTest >> testTheEndOfTheRange [
	"From half way to the next power of two on it is infinite, however far behind the point the text says so."
	| half |
	half := (1 bitShift: 1024) - (1 bitShift: 970).
	self assertText: half printString , '.0' equals: Float infinity.
	self assertText: half printString , '.' , (self zeros: 5000) , '1' equals: Float infinity.
	self assertText: (half - 1) printString , '.0' equals: Float fmax.
	self assertText: (half - 1) printString , '.' , (String new: 5000 withAll: $9) equals: Float fmax.
	self assertText: (String new: 309 withAll: $9) , '.0' equals: Float infinity.
	self assertText: (String new: 5000 withAll: $9) , '.0' equals: Float infinity.
	self assertText: (String new: 5000 withAll: $9) , '.9e-4692' equals: 1.0e308.
	self assertText: '0.' , (self zeros: 5000) , '9' equals: 0.0
]

{ #category : #tests }
DecimalTextTest >> testTheExponentCountsTogetherWithTheDigits [
	"The digits of a long text take back what an exponent as large says."
	| count |
	count := 5000.
	{ -1 -> 0.1. 0 -> 1.0. 1 -> 10.0 } do: [ :each |
		self assertText: '0.' , (self zeros: count) , '1e' , (count + 1 + each key) printString equals: each value.
		self assertText: '1' , (self zeros: count) , '.0e' , (each key - count) printString equals: each value.
		self assert: each value equals: (Json parse: '1' , (self zeros: count) , 'e' , (each key - count) printString) ].
	self assertText: '0.' , (self zeros: count) , '0e' , count printString equals: 0.0.
	self assertText: '1.5e' , (self zeros: count) , '2' equals: 150.0.
	self assertText: '1.5e-' , (self zeros: count) , '2' equals: 0.015
]

{ #category : #tests }
DecimalTextTest >> testAnExponentThatIsLongItself [
	"Only JSON has no limit for it."
	| exponent |
	exponent := String new: 3000 withAll: $9.
	self assert: Float infinity equals: (Json parse: '1e' , exponent).
	self assert: Float infinity negated equals: (Json parse: '-0.001e+' , exponent).
	self assert: 0.0 equals: (Json parse: '12345.6e-' , exponent).
	{ '0'. '0.0'. '0.000' } do: [ :zero |
		{ 'e'. 'e-' } do: [ :sign |
			self assert: 0.0 equals: (Json parse: zero , sign , exponent).
			self deny: (Json parse: zero , sign , exponent) isNegativeZero.
			self assert: (Json parse: '-' , zero , sign , exponent) isNegativeZero ] ].
	self assert: Float infinity equals: (Json parse: '1e1000000000000000').
	self assert: 0.0 equals: (Json parse: '1e-1000000000000000')
]

{ #category : #tests }
DecimalTextTest >> testWhatIsNoFloatKeepsAllItsDigits [
	| part |
	#(799 800 801 2000) do: [ :count | | digits |
		digits := (String new: count - 1 withAll: $7) , '3'.
		self assert: digits equals: (Json parse: digits) printString.
		self assert: digits equals: digits asNumber printString.
		self assert: '-' , digits equals: (Json parse: '-' , digits) printString.
		self assert: (Json parse: digits) + 1 equals: (Json parse: (digits copyFrom: 1 to: count - 1) , '4') ].
	part := ('0.' , (String new: 900 withAll: $7) , 's') asNumber.
	self assert: part isScaledDecimal.
	self assert: 900 equals: part scale.
	self assert: (Fraction numerator: (10 raisedTo: 900) - 1 * 7 // 9 denominator: (10 raisedTo: 900)) equals: part asFraction.
	self assert: 100.0 equals: (Json parse: '1e2').
	self assert: (Json parse: '10e-1') class == Float
]

{ #category : #tests }
DecimalTextTest >> testWhatFollowsALongNumberIsReadNext [
	| long stream |
	long := (String new: 900 withAll: $7) , '.' , (String new: 900 withAll: $7) , 'e-899'.
	self assert: 7.777777777777778 equals: ((Json parse: '[' , long , ',2,' , long , ']') at: 1).
	self assert: 2 equals: ((Json parse: '[' , long , ',2,' , long , ']') at: 2).
	self assert: 5 equals: ((Json parse: '{"a":' , long , ',"b":5}') at: 'b').
	stream := ReadStream on: long , ' rest'.
	self assert: 7.777777777777778 equals: (Number readFrom: stream).
	self assert: ' rest' equals: stream upToEnd
]

{ #category : #tests }
DecimalTextTest >> testALongFractionInAnotherRadix [
	"Its Floats are added digit by digit, as the compiler does it (NumberParts >> radixFloatValue)."
	{ '2' -> '1'. '7' -> '6'. '14' -> 'D'. '16' -> 'F'. '34' -> 'X' } do: [ :each | | text |
		text := each key , 'r0.' , (String new: 1200 withAll: (each value at: 1)).
		self assert: (text asNumber - 1.0) abs <= Float epsilon.
		self assert: text asNumber equals: (NumberParts parse: text) floatValue ]
]
