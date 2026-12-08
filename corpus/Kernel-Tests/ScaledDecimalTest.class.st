"ScaledDecimal in the baseline numeric domain (spec §1.8.4; the administrator's decision D175;
slice WS-L1a2): the literal forms and their values and scales (D176), equality, hashing
and the order by exact value whatever the scale and across the four kinds, hashed collections
mixing the kinds, representation identity and printing, which round-trips through the literal
both on the Rust path (Compiler evaluate:) and in the image (Number readFrom:), the scale rules of
the arithmetic, the conversions, rounding and truncation, the errors, the bound on the scale
(1000) and the comparisons' fallback. The value is exact and the scale governs printing only (the
administrator's decision D176), so values that print alike can differ: testEqualityIsExactNotPrinted."
Class {
	#name : #ScaledDecimalTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
ScaledDecimalTest >> testLiteralsDenoteTheirExactValueAndScale [
	self assert: ScaledDecimal equals: 1.50s2 class.
	self assert: 3 equals: 1.50s2 numerator.
	self assert: 2 equals: 1.50s2 denominator.
	self assert: 2 equals: 1.50s2 scale.
	self assert: 2 equals: 1.5s2 scale.
	self assert: 1 equals: 1s2 numerator.
	self assert: 1 equals: 1s2 denominator.
	self assert: 2 equals: 1s2 scale.
	self assert: -13 equals: -3.25s2 numerator.
	self assert: 4 equals: -3.25s2 denominator.
	self assert: 0 equals: 3s scale.
	self assert: 1 equals: 1.5s scale.
	self assert: 3 equals: 1.234s2 scale. "the greater of the written scale and the fraction digits (D176)"
	self assert: 617 / 500 equals: 1.234s2.
	self assert: 1 equals: 1.5s0 scale.
	self assert: 5 equals: 3.14159s2 scale.
	self assert: '3.14159s5' equals: 3.14159s2 printString.
	self assert: 0 equals: -0.00s2 numerator.
	self assert: (2 raisedTo: 100) + (1 / 2) equals: 1267650600228229401496703205376.5s1.
	self assert: #(1.5s1 2s) first class equals: ScaledDecimal.
	self assert: 2 equals: { 1.5s1. 2s2 } last scale
]

{ #category : #tests }
ScaledDecimalTest >> testEqualityIgnoresTheScale [
	"D175: =, hash and the order by exact rational value, as ANSI, Pharo and VisualWorks."
	self assert: 0s2 = 0.
	self assert: 0 = 0s2.
	self assert: 1.5s1 = (3 / 2).
	self assert: (3 / 2) = 1.5s1.
	self assert: 1.5s1 = 1.5.
	self assert: 1.5 = 1.5s1.
	self assert: 1.5s1 = 1.50s2.
	self assert: 0s2 = -0.0.
	self deny: 1.5s1 = 1.6s1.
	self deny: (1 / 3) = (1 / 3 asScaledDecimal: 2) asFloat.
	self assert: (1 / 3) = (1 / 3 asScaledDecimal: 2).
	self deny: 1.5s1 = nil.
	self deny: 1.5s1 = '1.5s1'.
	self assert: 1.5s1 hash equals: (3 / 2) hash.
	self assert: 1.5s1 hash equals: 1.5 hash.
	self assert: 1.5s1 hash equals: 1.50s2 hash.
	self assert: 0s2 hash equals: 0 hash.
	self assert: 0s2 hash equals: 0.0 hash.
	self assert: 0s2 hash equals: -0.0 hash.
	self assert: 3s4 hash equals: 3 hash.
	self assert: (2 raisedTo: 70) hash equals: ((2 raisedTo: 70) asScaledDecimal: 3) hash
]

{ #category : #tests }
ScaledDecimalTest >> testRepresentationIdentityAndClassStayDistinct [
	self deny: 1.5s1 == (3 / 2).
	self deny: 1.5s1 == 1.50s2.
	self deny: 1.5s1 == 1.5.
	self deny: 0s2 == 0.
	self assert: 1.5s1 == 1.5s1.
	self assert: 1.5s1 == (3 / 2 asScaledDecimal: 1).
	self assert: '1.5s1' equals: 1.5s1 printString.
	self assert: '(3/2)' equals: (3 / 2) printString.
	self assert: 1.5s1 isNumber.
	self assert: 1.5s1 isScaledDecimal.
	self deny: (3 / 2) isScaledDecimal.
	self deny: 1.5s1 isFraction.
	self deny: 1.5s1 isInteger.
	self deny: 1.5s1 isFloat.
	self assert: 1.5s1 isValue
]

{ #category : #tests }
ScaledDecimalTest >> testHashedCollectionsMixTheKinds [
	| zeros set dictionary |
	zeros := Set new.
	zeros add: 0; add: 0s2; add: 0.0.
	self assert: 1 equals: zeros size.
	set := Set new.
	set add: 1.5s1; add: 1.50s2; add: 3 / 2; add: 1.5; add: 2s3; add: 2.
	self assert: 2 equals: set size.
	self assert: (set includes: 1.500s3).
	self assert: (set includes: 2.0).
	dictionary := Dictionary new.
	dictionary at: 1.5 put: #float.
	dictionary at: 1.50s2 put: #scaled.
	self assert: 1 equals: dictionary size.
	self assert: #scaled equals: (dictionary at: 3 / 2).
	self assert: #scaled equals: (dictionary at: 1.5s1)
]

{ #category : #tests }
ScaledDecimalTest >> testTheOrderIsTotalAcrossTheFourKinds [
	| numbers |
	self assert: 1.5s1 < 2.
	self assert: 2 > 1.5s1.
	self assert: 1.5s1 <= (3 / 2).
	self assert: 1.5s1 >= 1.5.
	self assert: 0.1s1 < 0.1 description: '0.1 holds a little more than one tenth'.
	self assert: (1 / 3) > 0.33s2.
	self assert: 1.5s1 < Float infinity.
	self assert: 1.5s1 < Float nan.
	self assert: Float infinity negated < -1.5s1.
	self assert: (2 raisedTo: 2000) > 1.5s1.
	self assert: 2 equals: (1.5s1 max: 2).
	self assert: 1.5s1 equals: (1.5s1 min: 2).
	numbers := { 0. 0s2. 0.0. -0.0. 1. 1s3. 1.5s1. 1.50s2. 3 / 2. 1.5. 0.1s1. 0.1. 1 / 10. 1 / 3.
		1 / 3 asScaledDecimal: 2. 0.33s2. -1.5s1. Float nan. Float infinity. Float infinity negated.
		2 raisedTo: 100. (2 raisedTo: 100) asScaledDecimal: 1 }.
	numbers do: [ :a |
		numbers do: [ :b | | holding |
			holding := (Array with: a < b with: a = b with: b < a) select: [ :each | each ].
			self assert: 1 equals: holding size.
			self assert: (a <= b) equals: (b < a) not.
			(a = b) ifTrue: [ self assert: a hash equals: b hash ] ] ]
]

{ #category : #tests }
ScaledDecimalTest >> testPrinting [
	self assert: '1.50s2' equals: 1.50s2 printString.
	self assert: '1.50s2' equals: 1.5s2 printString.
	self assert: '1.00s2' equals: 1s2 printString.
	self assert: '-3.25s2' equals: -3.25s2 printString.
	self assert: '3s0' equals: 3s printString.
	self assert: '0.00s2' equals: 0s2 printString.
	self assert: '0.00s2' equals: -0.00s2 printString.
	self assert: '-0.50s2' equals: -0.5s2 printString.
	self assert: '1.234s3' equals: 1.234s2 printString.
	self assert: '0.33s2' equals: (1s2 / 3) printString.
	self assert: '0.67s2' equals: (2s2 / 3) printString.
	self assert: '-0.33s2' equals: (-1s2 / 3) printString.
	self assert: '0.13s2' equals: (1 / 8 asScaledDecimal: 2) printString. "a half away from zero"
	self assert: '-0.13s2' equals: (-1 / 8 asScaledDecimal: 2) printString.
	self assert: '1.50s2' equals: (1.50s2 printString: 10).
	self assert: '1.500' equals: (1.5s1 printShowingDecimalPlaces: 3).
	self should: [ 1.5s1 printString: 16 ] raise: Error
]

{ #category : #tests }
ScaledDecimalTest >> testPrintingRoundTripsThroughTheLiteral [
	"A value exact at its scale prints its own literal: the Rust path (Compiler evaluate:) and the
	image's reading (Number readFrom:) answer a ScaledDecimal == to it, scale included."
	{ 1.50s2. 1s2. -3.25s2. 3s. 0s2. 1.5s1. 1.234s3. 0.001s3. 1267650600228229401496703205376.5s1.
		(2 raisedTo: 70) asScaledDecimal: 4. 7 / 4 asScaledDecimal: 5 } do: [ :each |
			self assert: (Compiler evaluate: each printString) == each description: each printString.
			self assert: (Number readFrom: each printString) == each description: each printString ].
	self deny: (Number readFrom: (1s2 / 3) printString) = (1s2 / 3) description: 'more digits than its scale'
]

{ #category : #tests }
ScaledDecimalTest >> testArithmeticKeepsTheLargerScale [
	| sum |
	sum := 1.5s1 + 1.25s2.
	self assert: ScaledDecimal equals: sum class.
	self assert: 2.75s2 == sum.
	self assert: 0.25s2 == (1.5s1 - 1.25s2).
	self assert: (15 / 8 asScaledDecimal: 2) == (1.5s1 * 1.25s2) description: 'the larger scale, not the sum (Pharo''s)'.
	self assert: '1.88s2' equals: (1.5s1 * 1.25s2) printString.
	self assert: 1.2s2 == (1.5s1 / 1.25s2).
	self assert: 2.5s1 == (1.5s1 + 1).
	self assert: 2.5s1 == (1 + 1.5s1).
	self assert: 0.5s1 == (1.5s1 - 1).
	self assert: -0.5s1 == (1 - 1.5s1).
	self assert: 3.0s1 == (1.5s1 * 2).
	self assert: 3.0s1 == (2 * 1.5s1).
	self assert: (3 / 4 asScaledDecimal: 1) == (1.5s1 / 2).
	self assert: (4 / 3 asScaledDecimal: 1) == (2 / 1.5s1).
	self assert: (1 / 3 asScaledDecimal: 2) + 1 == ((1 / 3) + 1s2).
	self assert: (4 / 3 asScaledDecimal: 2) == (1s2 + (1 / 3)).
	self assert: 2 equals: ((1 / 3) + 1s2) scale.
	self assert: (1 / 6 asScaledDecimal: 1) == (0.5s1 * (1 / 3)).
	self assert: Float equals: (1.5s1 + 1.5) class.
	self assert: 3.0 equals: 1.5s1 + 1.5.
	self assert: 3.0 equals: 1.5 + 1.5s1.
	self assert: Float equals: (1.5 * 1.5s1) class.
	self assert: 0.75 equals: 1.5s1 / 2.0.
	self assert: -1.5s1 == 1.5s1 negated.
	self assert: 1.5s1 == -1.5s1 abs.
	self assert: (9 / 4 asScaledDecimal: 1) == 1.5s1 squared.
	self assert: (2 / 3 asScaledDecimal: 1) == 1.5s1 reciprocal.
	self assert: (27 / 8 asScaledDecimal: 1) == (1.5s1 raisedTo: 3).
	self assert: 1s1 == (1.5s1 raisedTo: 0).
	self assert: (4 / 9 asScaledDecimal: 1) == (1.5s1 raisedTo: -2).
	self assert: 1 equals: 1.5s1 // 1.
	self assert: 0.5s1 == (1.5s1 \\ 1).
	self assert: 2 equals: 3 // 1.5s1.
	self assert: 0s1 == (3 \\ 1.5s1).
	self assert: 2 equals: (3.25s2 quo: 1.5s1).
	self assert: 0.25s2 == (3.25s2 rem: 1.5s1)
]

{ #category : #tests }
ScaledDecimalTest >> testConversions [
	self assert: 3.00s2 == (3 asScaledDecimal: 2).
	self assert: '3.00s2' equals: (3 asScaledDecimal: 2) printString.
	self assert: 1.5s1 == (3 / 2 asScaledDecimal: 1).
	self assert: 1.50s2 == (1.5s1 asScaledDecimal: 2).
	self assert: 1.5s1 == (1.50s2 asScaledDecimal: 1).
	self assert: (1 / 3) equals: (1 / 3 asScaledDecimal: 2). "the value is kept, not rounded"
	self assert: 0.1 equals: (0.1 asScaledDecimal: 1). "a Float gives the dyadic rational it holds"
	self deny: 0.1s1 = (0.1 asScaledDecimal: 1).
	self assert: '0.1s1' equals: (0.1 asScaledDecimal: 1) printString.
	self assert: 0.1s1 == ((0.1 roundTo: 1 / 10) asScaledDecimal: 1).
	self assert: 1.5 equals: 1.5s1 asFloat.
	self assert: Float equals: 1.5s1 asFloat class.
	self assert: (3 / 2) == 1.5s1 asFraction.
	self assert: 3 == 3.00s2 asFraction.
	self assert: 1 equals: 1.5s1 asInteger.
	self assert: 1.5s1 == 1.5s1 asNumber.
	self should: [ Float nan asScaledDecimal: 2 ] raise: Error.
	self should: [ 1 asScaledDecimal: -1 ] raise: InvalidArgument.
	self should: [ 1 asScaledDecimal: 1.5 ] raise: InvalidArgument.
	self should: [ ScaledDecimal numerator: 1 denominator: 0 scale: 2 ] raise: ZeroDivide.
	self should: [ ScaledDecimal numerator: 1.5 denominator: 1 scale: 2 ] raise: InvalidArgument.
	self should: [ ScaledDecimal new ] raise: Error
]

{ #category : #tests }
ScaledDecimalTest >> testEqualityIsExactNotPrinted [
	"D176: the value is the exact fraction and the scale governs printing only. Values that print
	alike are unequal when their exact values differ, a hashed collection keeps both, the
	printString of a value finer than its scale reads back as another value, and roundTo: gives
	the value exact at the scale."
	| third tenth set |
	third := 1 / 3 asScaledDecimal: 2.
	tenth := 0.1 asScaledDecimal: 2.
	self assert: third printString equals: 0.33s2 printString.
	self deny: third = 0.33s2.
	self assert: tenth printString equals: 0.10s2 printString.
	self deny: tenth = 0.10s2.
	set := Set new.
	set add: third; add: 0.33s2; add: tenth; add: 0.10s2.
	self assert: 4 equals: set size.
	self deny: (Number readFrom: third printString) = third.
	self assert: 0.33s2 == (third roundTo: 0.01s2).
	self assert: 0.10s2 == (tenth roundTo: 0.01s2).
	self assert: (third roundTo: 0.01s2) printString equals: third printString
]

{ #category : #tests }
ScaledDecimalTest >> testTheScaleIsBounded [
	"No scale exceeds ScaledDecimal maxScale, 1000: the literal, the constructor and so
	asScaledDecimal: and the arithmetic results, which keep the larger scale, and completion refuse
	a greater one; an object with one, which the runtime takes for no number, prints its fields."
	| storage |
	self assert: 1000 equals: ScaledDecimal maxScale.
	self assert: 1000 equals: (1 asScaledDecimal: 1000) scale.
	self assert: 1000 equals: (Compiler evaluate: '1.5s1000') scale.
	self assert: 1000 equals: (Number readFrom: '1.5s1000') scale.
	self assert: 1000 equals: ((1 asScaledDecimal: 1000) * 1.5s1) scale.
	self assert: ((1 / 3 asScaledDecimal: 1000) printString endsWith: '3333s1000').
	self should: [ 1 asScaledDecimal: 1001 ] raise: InvalidArgument.
	self should: [ 1 asScaledDecimal: SmallInteger maxVal ] raise: InvalidArgument.
	self should: [ 1.5s1 asScaledDecimal: 1001 ] raise: InvalidArgument.
	self should: [ ScaledDecimal numerator: 3 denominator: 2 scale: 1001 ] raise: InvalidArgument.
	self should: [ Compiler evaluate: '1s1001' ] raise: Error.
	self should: [ Compiler evaluate: '1s4000000000' ] raise: Error.
	self should: [ Number readFrom: '1s1001' ] raise: InvalidArgument.
	storage := ScaledDecimal basicNew.
	self assert: 'a ScaledDecimal (nil/nil, scale nil)' equals: storage printString.
	storage setNumerator: 3 denominator: 2 scale: 1001.
	self should: [ storage complete ] raise: Error.
	self assert: 'a ScaledDecimal (3/2, scale 1001)' equals: storage printString.
	self deny: storage = (3 / 2).
	self assert: storage < 2
]

{ #category : #tests }
ScaledDecimalTest >> testComparisonFallbackTerminates [
	"When the comparison primitive fails, my exact value compares instead, so the fallback never
	comes back to a ScaledDecimal's comparison: an instance the runtime does not take for a
	number (here construction storage, not completed) still compares by its value, both ways,
	and an argument that is no number is refused."
	| storage |
	storage := ScaledDecimal basicNew.
	storage setNumerator: 3 denominator: 2 scale: 1.
	self assert: storage < 2.
	self assert: storage > 1.
	self assert: storage <= 1.5s1.
	self assert: storage >= (3 / 2).
	self assert: 2 > storage.
	self assert: 1.5s1 >= storage.
	self should: [ storage < 'text' ] raise: MessageNotUnderstood
]

{ #category : #tests }
ScaledDecimalTest >> testRoundingAndTruncation [
	self assert: 1 equals: 1.75s2 truncated.
	self assert: -1 equals: -1.75s2 truncated.
	self assert: 2 equals: 1.75s2 rounded.
	self assert: -2 equals: -1.75s2 rounded.
	self assert: 3 equals: 2.5s1 rounded. "a half away from zero"
	self assert: -3 equals: -2.5s1 rounded.
	self assert: 1 equals: 1.75s2 floor.
	self assert: -2 equals: -1.75s2 floor.
	self assert: 2 equals: 1.75s2 ceiling.
	self assert: -1 equals: -1.75s2 ceiling.
	self assert: SmallInteger equals: 1.75s2 rounded class.
	self assert: 1 equals: 1.75s2 integerPart.
	self assert: 0.75s2 == 1.75s2 fractionPart.
	self assert: 1.23s2 == (1.234s3 roundTo: 0.01s2).
	self assert: 1.24s2 == (1.235s3 roundTo: 0.01s2).
	self assert: 1.23s2 == (1.239s3 truncateTo: 0.01s2).
	self assert: 1.5s1 == (1.3s1 roundTo: 0.5s1).
	self assert: 2s1 == (1.75s2 roundTo: 1s1).
	self assert: 1 equals: 1.5s1 sign.
	self assert: -1 equals: -1.5s1 sign.
	self assert: 0 equals: 0s2 sign.
	self assert: 0s2 isZero.
	self assert: -1.5s1 negative.
	self assert: 1.5s1 strictlyPositive
]

{ #category : #tests }
ScaledDecimalTest >> testErrors [
	self should: [ 1s2 / 0 ] raise: ZeroDivide.
	self should: [ 1s2 / 0s2 ] raise: ZeroDivide.
	self should: [ 1s2 / (0 / 1) ] raise: ZeroDivide.
	self should: [ 1 / 0s2 ] raise: ZeroDivide.
	self should: [ (1 / 2) / 0s2 ] raise: ZeroDivide.
	self should: [ 1s2 // 0 ] raise: ZeroDivide.
	self should: [ 1s2 \\ 0s1 ] raise: ZeroDivide.
	self should: [ 0s2 reciprocal ] raise: ZeroDivide.
	self assert: 1s2 equals: ([ 1s2 / 0 ] on: ZeroDivide do: [ :e | e dividend ]).
	self assert: Float infinity equals: 1s2 / 0.0. "a Float divisor gives IEEE division"
	self should: [ 1.5s1 + nil ] raise: MessageNotUnderstood.
	self should: [ 1.5s1 < 'text' ] raise: MessageNotUnderstood
]
