"The Number, Integer and Float selectors slice WS-L1a adds (library audit section 7, L1a) and its
three fixes: Float >> integerPart answers a Float; //, \\, quo: and rem: signal ZeroDivide for a
float zero divisor (ANSI §5.6.2); Float's characterization constants, the conversions, logarithms
exact where they can be (floorLog:), the printing of radixes and decimal places, the bit masks,
isPrime, and Number class >> readFrom: in the syntax of a numeric literal."
Class {
	#name : #NumberProtocolTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
NumberProtocolTest >> testIntegerPartOfAFloatIsAFloat [
	self assert: -2.0 equals: -2.5 integerPart.
	self assert: -2.5 integerPart isFloat.
	self assert: 3.0 equals: 3.7 integerPart.
	self assert: -0.5 integerPart isNegativeZero.
	self assert: Float infinity equals: Float infinity integerPart.
	self assert: 7 equals: 7 integerPart.
	self assert: 1 equals: (3/2) integerPart.
	self assert: 0.25 equals: 3.25 fractionPart
]

{ #category : #tests }
NumberProtocolTest >> testAFloatZeroDivisorSignalsZeroDivide [
	"ANSI §5.6.2.5, §5.6.2.9, §5.6.2.26, §5.6.2.30: no integer quotient by zero, a float zero too."
	#(#// #\\ #quo: #rem:) do: [ :selector |
		self should: [ 5 perform: selector with: 0.0 ] raise: ZeroDivide.
		self should: [ 5.5 perform: selector with: 0.0 ] raise: ZeroDivide.
		self should: [ 5.5 perform: selector with: 0 ] raise: ZeroDivide.
		self should: [ (1/2) perform: selector with: 0 ] raise: ZeroDivide.
		self should: [ 5 perform: selector with: 0 ] raise: ZeroDivide ].
	self assert: 5 equals: ([ 5 // 0.0 ] on: ZeroDivide do: [ :e | e dividend ]).
	self assert: 5.5 equals: ([ 5.5 \\ 0.0 ] on: ZeroDivide do: [ :e | e dividend ]).
	self assert: Float infinity equals: 1.0 / 0.0.
	self assert: 2 equals: 5.5 // 2.
	self assert: 1.5 equals: 5.5 \\ 2
]

{ #category : #tests }
NumberProtocolTest >> testConversions [
	self assert: 3.0 equals: 3 asFloatD.
	self assert: 3.0 equals: 3 asFloatE.
	self assert: 3.0 equals: 3 asFloatQ.
	self assert: (3602879701896397/36028797018963968) equals: 0.1 asFraction.
	self assert: (1/2) equals: 0.5 asFraction.
	self assert: 3 equals: 3 asFraction.
	self assert: (1/3) equals: (1/3) asFraction.
	self assert: (10 raisedTo: 20) equals: 1.0e20 asFraction.
	self assert: (1 bitShift: 1074) reciprocal equals: Float fminDenormalized asFraction.
	self should: [ Float nan asFraction ] raise: Error.
	self assert: 3 equals: 3 numerator.
	self assert: 1 equals: 3 denominator
]

{ #category : #tests }
NumberProtocolTest >> testAsFloatRoundsAnExactValueOnce [
	"asFloat of a Fraction or a ScaledDecimal is the nearest Float, round to nearest even. The
	quotient of its two rounded parts is another one: 3002399751580332.0 in the first case; infinity
	by infinity, or a number by infinity, where a part is beyond the range."
	| large least |
	self assert: 3002399751580331.5 equals: (9007199254740995 / 3) asFloat.
	self assert: -3002399751580331.5 equals: (-9007199254740995 / 3) asFloat.
	self assert: 3002399751580331.5 equals: (9007199254740995 / 3 asScaledDecimal: 2) asFloat.
	large := 10 raisedTo: 400.
	self assert: 1.0 equals: ((large + 1) / large) asFloat.
	self assert: 1.0 equals: ((large + 1) / large asScaledDecimal: 400) asFloat.
	self assert: 10.0 equals: ((large + 1) / (10 raisedTo: 399)) asFloat.
	self assert: 1.0e-100 equals: ((10 raisedTo: 300) / (large + 1)) asFloat.
	self assert: Float infinity equals: ((large + 1) / 3) asFloat.
	self assert: Float negativeInfinity equals: ((large + 1) / -3) asFloat.
	"The least subnormal is 1 / 2^1074: just under one and a half of it is it, not the double."
	least := Float fminDenormalized.
	self assert: least equals: (1 / (2 raisedTo: 1074)) asFloat.
	self assert: least equals: (3 * (2 raisedTo: 59) - 1 / (2 raisedTo: 1134)) asFloat.
	self assert: 2.0 * least equals: (3 / (2 raisedTo: 1075)) asFloat.
	self assert: 0.0 equals: (1 / (2 raisedTo: 1075)) asFloat.
	"The IEEE relations compare the nearest Floats (§1.5); = and hash are exact and convert nothing."
	self assert: (9007199254740995 / 3 ieeeEquals: 3002399751580331.5).
	self deny: (9007199254740995 / 3 ieeeLessThan: 3002399751580331.5).
	self deny: 9007199254740995 / 3 = 3002399751580331.5
]

{ #category : #tests }
NumberProtocolTest >> testAsFloatWhereThePrimitiveFails [
	"Storage not completed yet is no number to the runtime; the method's body converts its parts, and
	the scale beyond maxScale does not matter."
	self assert: 3002399751580331.5
		equals: (Fraction basicNew setNumerator: 9007199254740995 denominator: 3; yourself) asFloat.
	self assert: 3002399751580331.5
		equals: (ScaledDecimal basicNew setNumerator: 9007199254740995 denominator: 3 scale: 1001; yourself) asFloat
]

{ #category : #tests }
NumberProtocolTest >> testPowersAndReciprocals [
	self assert: 1024 equals: (2 raisedToInteger: 10).
	self assert: (1/4) equals: (2 raisedToInteger: -2).
	self assert: 8.0 equals: (2.0 raisedToInteger: 3).
	self should: [ 2 raisedToInteger: 0.5 ] raise: InvalidArgument.
	self assert: 8 equals: 2 ** 3.
	self assert: ((4 ** (1/2)) - 2.0) abs < 1.0e-15.
	self assert: (1/4) equals: 4 reciprocal.
	self assert: (3/2) equals: (2/3) reciprocal.
	self assert: 2.0 equals: 0.5 reciprocal.
	self should: [ 0 reciprocal ] raise: ZeroDivide
]

{ #category : #tests }
NumberProtocolTest >> testADivisionByZeroHasTheValueItIsResumedWith [
	"§5.5.5, ANSI §5.6.2: resume: gives the value to the expression that divides, as it is, whatever it is. That is so
	for every receiver and every zero, a Fraction among them, and the dividend is the receiver."
	| zeros values |
	zeros := { 0. 0s2. Fraction numerator: 0 denominator: 1 }.
	values := { 5. 2 raisedTo: 100. 3/4. 2.5. 1.25s2. nil. 'text' }.
	{ 7. 2 raisedTo: 100. 1/2. 3.14s2 } do: [ :dividend | zeros do: [ :zero |
		#(#/ #// #\\ #quo: #rem:) do: [ :selector | values do: [ :value | | answer |
			answer := [ dividend perform: selector with: zero ]
				on: ZeroDivide
				do: [ :e | self assert: dividend equals: e dividend. e resume: value ].
			self assert: { value class. value } equals: { answer class. answer } ] ] ] ].
	zeros do: [ :zero | values do: [ :value | | answer |
		answer := [ zero reciprocal ] on: ZeroDivide do: [ :e | self assert: 1 equals: e dividend. e resume: value ].
		self assert: { value class. value } equals: { answer class. answer } ] ].
	self assert: 1/2 equals: ([ 1/2 / 0 ] on: ZeroDivide do: [ :e | e dividend ]).
	"A power goes on with the reciprocal. That of a ScaledDecimal has its scale, where it is a number."
	self assert: '5.00s2' equals: ([ 0s2 raisedTo: -1 ] on: ZeroDivide do: [ :e | e resume: 5 ]) printString.
	self assert: nil equals: ([ 0s2 raisedTo: -1 ] on: ZeroDivide do: [ :e | e resume: nil ])
]

{ #category : #tests }
NumberProtocolTest >> testADivisionByZeroIsRetried [
	"The handler has put the divisor right."
	{ 7 -> (7/4). 1/2 -> (1/8). 3s2 -> 0.75s2 } do: [ :each |
		{ 0. 0s2. Fraction numerator: 0 denominator: 1 } do: [ :zero | | var divisor |
			divisor := zero.
			self assert: each value equals: ([ each key / divisor ]
				on: ZeroDivide
				do: [ :e | divisor := 4. e retry ]) ] ]
]

{ #category : #tests }
NumberProtocolTest >> testRoundingToAMultiple [
	self assert: 15 equals: (17 roundTo: 5).
	self assert: 20 equals: (18 roundTo: 5).
	self assert: (7/2) equals: ((10/3) roundTo: (1/2)).
	self assert: 15 equals: (17 truncateTo: 5).
	self assert: -15 equals: (-17 truncateTo: 5)
]

{ #category : #tests }
NumberProtocolTest >> testLogarithms [
	"libm's results, within an ulp on every platform; floorLog: is exact."
	self assert: (100 log - 2.0) abs < 1.0e-15.
	self assert: ((1000 log: 10) - 3.0) abs < 1.0e-15.
	self assert: ((8 log: 2) - 3.0) abs < 1.0e-15.
	self assert: 0.0 equals: 1.0 log.
	self assert: 3 equals: (1000 floorLog: 10).
	self assert: 2 equals: (999 floorLog: 10).
	self assert: -3 equals: (0.001 floorLog: 10).
	self assert: -10 equals: ((1/1024) floorLog: 2).
	self assert: 300 equals: (1.0e300 floorLog: 10).
	self assert: 100 equals: ((10 raisedTo: 100) floorLog: 10).
	self assert: 99 equals: (((10 raisedTo: 100) - 1) floorLog: 10)
]

{ #category : #tests }
NumberProtocolTest >> testTrigonometryAndAngles [
	self assert: ((0.5 arcCos - (Float pi / 3)) abs < 1.0e-15).
	self assert: ((0.5 arcSin - (Float pi / 6)) abs < 1.0e-15).
	self assert: (((Float pi / 4) tan - 1.0) abs < 1.0e-15).
	self assert: 2.0 arcSin isNaN.
	self assert: Float pi equals: 180 degreesToRadians.
	self assert: 180.0 equals: Float pi radiansToDegrees
]

{ #category : #tests }
NumberProtocolTest >> testFloatCharacterization [
	"ANSI's <floatCharacterization> (§5.6.7): binary64's."
	self assert: 2 equals: Float radix.
	self assert: 53 equals: Float precision.
	self assert: 1023 equals: Float emax.
	self assert: -1022 equals: Float emin.
	self assert: Float denormalized.
	self assert: 1.0 + Float epsilon > 1.0.
	self assert: 1.0 + (Float epsilon / 2.0) = 1.0.
	self assert: 1.7976931348623157e308 equals: Float fmax.
	self assert: Float fmax * 2.0 equals: Float infinity.
	self assert: 2.2250738585072014e-308 equals: Float fminNormalized.
	self assert: (1 bitShift: 1074) reciprocal equals: Float fminDenormalized asFraction.
	self assert: 0.0 equals: Float fminDenormalized / 2.0.
	self assert: Float fminDenormalized equals: Float fmin
]

{ #category : #tests }
NumberProtocolTest >> testBitManipulation [
	self assert: (2r1010 allMask: 2r1000).
	self deny: (2r1010 allMask: 2r1001).
	self assert: (2r1010 anyMask: 2r0011).
	self deny: (2r1010 anyMask: 2r0101).
	self assert: (2r1010 noMask: 2r0101).
	self assert: 4 equals: (0 bitAt: 3 put: 1).
	self assert: 14 equals: (15 bitAt: 1 put: 0).
	self assert: 0 equals: 0 highBit.
	self assert: 1 equals: 1 highBit.
	self assert: 8 equals: 255 highBit.
	self assert: 101 equals: (1 bitShift: 100) highBit.
	self should: [ -1 highBit ] raise: Error.
	self assert: 1024 equals: 1 << 10.
	self assert: 128 equals: 1024 >> 3.
	self assert: -4 equals: -8 >> 1
]

{ #category : #tests }
NumberProtocolTest >> testIsPrime [
	self assert: #(2 3 5 7 11 13 17 19 23 29 31 37 41 43 47 53 59) asArray equals: ((1 to: 60) select: [ :each | each isPrime ]).
	self deny: 0 isPrime.
	self deny: -7 isPrime.
	self assert: 1000000007 isPrime.
	self deny: 1000000008 isPrime.
	self deny: 561 isPrime.
	self assert: 2305843009213693951 isPrime.
	self assert: ((2 raisedTo: 89) - 1) isPrime.
	self deny: ((2 raisedTo: 89) + 1) isPrime.
	self deny: 3825123056546413051 isPrime.
	self assert: 4 equals: (3 raisedTo: 4 modulo: 7)
]

{ #category : #tests }
NumberProtocolTest >> testPrinting [
	| builder |
	self assert: '16rFF' equals: (255 printStringRadix: 16).
	self assert: '-16rFF' equals: (-255 printStringRadix: 16).
	self assert: '2r101' equals: (5 printStringRadix: 2).
	self assert: 'FF' equals: 255 printStringHex.
	builder := StringBuilder new.
	255 printOn: builder base: 16 showRadix: false.
	self assert: 'FF' equals: builder contents.
	self assert: '007' equals: (7 printPaddedWith: $0 to: 3).
	self assert: '-07' equals: (-7 printPaddedWith: $0 to: 3).
	self assert: '1234' equals: (1234 printPaddedWith: $  to: 2).
	self assert: '3.14' equals: (3.14159 printShowingDecimalPlaces: 2).
	self assert: '2.00' equals: (2 printShowingDecimalPlaces: 2).
	self assert: '3' equals: (2.5 printShowingDecimalPlaces: 0).
	self assert: '0.050' equals: (0.05 printShowingDecimalPlaces: 3).
	self assert: '0.3333' equals: ((1/3) printShowingDecimalPlaces: 4).
	self assert: '-12.3' equals: (-12.345 printShowingDecimalPlaces: 1).
	self assert: 'Infinity' equals: (Float infinity printShowingDecimalPlaces: 2)
]

{ #category : #tests }
NumberProtocolTest >> testLongIntegersAreReadAndPrintedDigitForDigit [
	"As the digits say one by one, around the lengths at which a number is put together from parts and taken apart
	into them, with zeros at the borders of the parts too."
	| random |
	random := Random seed: 7.
	#(2 3 10 11 16 36) do: [ :base |
		#(1 2 10 11 12 17 18 19 22 23 36 37 54 55 73 145 400) do: [ :count |
			{ [ :index | (random nextInt: base) - 1 ]. [ :index | base - 1 ]. [ :index | index = 1 ifTrue: [ 1 ] ifFalse: [ 0 ] ].
			[ :index | index \\ 18 = 1 ifTrue: [ 1 ] ifFalse: [ 0 ] ] } do: [ :digitAt | | digits value text |
				digits := (1 to: count) collect: [ :index | index = 1 ifTrue: [ (digitAt value: index) max: 1 ] ifFalse: [ digitAt value: index ] ].
				value := digits inject: 0 into: [ :sum :each | sum * base + each ].
				text := String streamContents: [ :out | digits do: [ :each | out nextPut: (Character digitValue: each) ] ].
				self
					assert: value equals: (Integer base: base digits: count at: [ :index | digits at: index ]);
					assert: text equals: (value printString: base);
					assert: '-' , text equals: (value negated printString: base);
					assert: value equals: (Number readFrom: base printString , 'r' , text) ] ] ]
]

{ #category : #tests }
NumberProtocolTest >> testAnIntegerOfManyDigitsIsReadAndPrintedAtOnce [
	"A hundred thousand digits: with a long multiplication or division for each of them it would take many seconds."
	| text value |
	text := String streamContents: [ :out | 25000 timesRepeat: [ out nextPutAll: '7013' ] ].
	value := text asInteger.
	self
		assert: 7013 * ((10 raisedTo: 100000) - 1) // 9999 equals: value;
		assert: text equals: value printString;
		assert: value negated equals: ('-' , text , ' and more') asInteger;
		assert: value equals: (Integer readFrom: text);
		assert: value equals: text asNumber
]

{ #category : #tests }
NumberProtocolTest >> testReadFrom [
	| var stream |
	self assert: 42 equals: (Number readFrom: '42').
	self assert: -150.0 equals: (Number readFrom: ' -1.5e2xyz').
	self assert: 255 equals: (Number readFrom: '16rFF').
	self assert: 0.1 equals: (Number readFrom: '0.1').
	self assert: 123 equals: (Integer readFrom: '123abc').
	self assert: -7 equals: (Integer readFrom: '-7').
	self assert: 12 equals: (Integer readFrom: '12.5').
	stream := ReadStream on: '12.5 rest'.
	self assert: 12.5 equals: (Number readFrom: stream).
	self assert: ' rest' equals: stream upToEnd.
	stream := ReadStream on: 'abc'.
	self should: [ Number readFrom: stream ] raise: InvalidArgument.
	self assert: 0 equals: stream position.
	self should: [ Integer readFrom: 'x' ] raise: InvalidArgument.
	self assert: 1.50s2 equals: (Number readFrom: '1.50s2').
	self assert: 2 equals: (Number readFrom: ' 1.50s2 rest') scale.
	stream := ReadStream on: '-3.25s2 rest'.
	self assert: '-3.25s2' equals: (Number readFrom: stream) printString.
	self assert: ' rest' equals: stream upToEnd.
	stream := ReadStream on: '16r1Fs2'.
	self should: [ Number readFrom: stream ] raise: InvalidArgument.
	self assert: 0 equals: stream position
]

{ #category : #tests }
NumberProtocolTest >> testAShiftSaysWhyItIsRefused [
	"More bits than any number has are refused before anything is built. The text of a wrong argument is
	for a wrong argument alone."
	| textOf |
	textOf := [ :receiver :count | [ receiver bitShift: count. #none ] on: Error do: [ :e | e return: e messageText ] ].
	{ 1. -1. 1 bitShift: 100 } do: [ :each |
		self assert: 'no room for the answer of bitShift: 2199023255552' equals: (textOf value: each value: (1 bitShift: 41)).
		self assert: 'no room for the answer of bitShift:' equals: (textOf value: each value: (1 bitShift: 70)).
		self assert: 'bitShift: needs an Integer argument' equals: (textOf value: each value: 'x').
		self assert: (each negative ifTrue: [ -1 ] ifFalse: [ 0 ]) equals: (each bitShift: (1 bitShift: 70) negated).
		self assert: (each negative ifTrue: [ -1 ] ifFalse: [ 0 ]) equals: (each bitShift: (1 bitShift: 62) negated) ].
	{ 40. 41. 61. 62. 70 } do: [ :power |
		self assert: 0 equals: (0 bitShift: (1 bitShift: power)).
		self assert: 0 equals: 0 << (1 bitShift: power) ]
]

{ #category : #tests }
NumberProtocolTest >> testAPowerWithoutRoomIsRefusedAtOnce [
	"Squaring up to a power of so many bits would take hours before it finds no room."
	| most |
	most := SmallInteger maxVal.
	{ 2. -3. 1 bitShift: 100. 3 / 2. 2 / 3. 1.5s1 } do: [ :base |
		{ most. most negated. 1 bitShift: 70 } do: [ :exponent |
			self
				assert: 'no room for the answer of raisedTo:'
				equals: ([ base raisedTo: exponent. #none ] on: Error do: [ :e | e return: e messageText ]) ] ].
	self assert: 1 equals: (1 raisedTo: most).
	self assert: -1 equals: (-1 raisedTo: most).
	self assert: 0 equals: (0 raisedTo: most).
	self assert: (1 bitShift: 1000) equals: (2 raisedTo: 1000).
	self assert: 1 / (1 bitShift: 1000) equals: (2 raisedTo: -1000).
	self assert: 9 / 4 equals: (3 / 2 raisedTo: 2)
]

{ #category : #tests }
NumberProtocolTest >> testALoopWithALiteralStepIsTheMethodsLoop [
	"The compiler inlines to:by:do: with a literal step and a literal block. The same loop with the block in a
	variable is a send of the method, and both do the same: up and down, over the ends of SmallInteger, and by
	a Float, whose steps add up."
	| var seen note answer |
	seen := OrderedCollection new.
	note := [ :each | seen add: each ].
	{ 0. 7. -3. 3 / 2. 2.5. SmallInteger maxVal - 1. SmallInteger minVal + 1. SmallInteger maxVal + 1 } do: [ :start |
		{ start - 7. start. start + 7 } do: [ :stop |
			| inlined |
			start to: stop by: 2 do: [ :i | seen add: i ].
			seen add: #end.
			start to: stop by: -3 do: [ :i | seen add: i ].
			inlined := seen asArray.
			seen := OrderedCollection new.
			start to: stop by: 2 do: note.
			seen add: #end.
			start to: stop by: -3 do: note.
			self assert: inlined equals: seen asArray.
			seen := OrderedCollection new ] ].
	0 to: 1 by: 0.1 do: [ :x | seen add: x ].
	1.5 to: 0 by: -0.75 do: [ :x | seen add: x ].
	answer := seen asArray.
	seen := OrderedCollection new.
	0 to: 1 by: 0.1 do: note.
	1.5 to: 0 by: -0.75 do: note.
	self assert: answer equals: seen asArray.
	self assert: 14 equals: answer size.
	seen := OrderedCollection new.
	self assert: 5 equals: (5 to: 1 by: -2 do: [ :i | seen add: i ]).
	self assert: { 5. 3. 1 } equals: seen asArray
]

{ #category : #tests }
NumberProtocolTest >> testAStepOfZeroIsAnError [
	self should: [ 1 to: 3 by: 0 do: [ :i | i ] ] raise: Error.
	self should: [ 1 to: 3 by: 0.0 do: [ :i | i ] ] raise: Error
]

{ #category : #tests }
NumberProtocolTest >> testTheSignOfAZero [
	"IEEE 754's abs has no sign, and negated turns it. In the order of numbers the two zeros are equal (§1.8.4), so sign, negative and positive make no difference, and max: and min: answer the argument. Printing and reading keep them apart."
	self assert: 0.0 == -0.0 abs.
	self assert: 0.0 == 0.0 abs.
	self assert: 3.5 == -3.5 abs.
	self assert: Float infinity == Float negativeInfinity abs.
	self assert: Float nan abs isNaN.
	self assert: -0.0 == 0.0 negated.
	self assert: 0.0 == -0.0 negated.
	#(0.0 -0.0) do: [ :zero |
		self assert: 0 == zero sign.
		self deny: zero negative.
		self assert: zero positive.
		self assert: 0 == zero rounded.
		self assert: 0 == zero truncated ].
	self assert: 0 == Float nan sign.
	self assert: (-0.0 max: 0.0) == 0.0.
	self assert: (0.0 max: -0.0) == -0.0.
	self assert: (-0.0 min: 0.0) == 0.0.
	self assert: (0.0 min: -0.0) == -0.0.
	self assert: '-0.0' equals: -0.0 printString.
	self assert: -0.0 == (Number readFrom: '-0.0')
]

{ #category : #tests }
NumberProtocolTest >> testRoundedLooksAtTheExactPartBehindThePoint [
	"A sum with 0.5 is rounded itself: 0.49999999999999994 gave 1, and an odd Integer above 2 ** 52 its neighbour."
	self assert: 0 == 0.49999999999999994 rounded.
	self assert: 0 == -0.49999999999999994 rounded.
	self assert: #(1 -1 3 -3 2 -2 0) equals: (#(0.5 -0.5 2.5 -2.5 2.4 -2.4 -0.4) collect: [ :each | each rounded ]) asLiteralArray.
	self assert: 4503599627370497 equals: 4503599627370497.0 rounded.
	self assert: -9007199254740991 equals: -9007199254740991.0 rounded.
	self assert: 1.0e300 truncated equals: 1.0e300 rounded.
	self should: [ Float nan rounded ] raise: Error.
	self should: [ Float infinity rounded ] raise: Error
]
