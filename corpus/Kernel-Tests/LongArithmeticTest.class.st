"LongArithmetic's products and quotients are those of the primitives, and none that it asks for is
longer than its mostWork, however long the number is that a text writes. That goes by counting and
not by the clock (CountedLongArithmetic)."
Class {
	#name : #LongArithmeticTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #private }
LongArithmeticTest >> naturalOf: bytes from: aRandom [
	"A natural number of about so many bytes: any, only ones, a power of two, or with long runs of zeros,
	where a guessed quotient is wrong soonest."
	| kind ones |
	kind := aRandom nextInt: 5.
	ones := (1 bitShift: bytes * 8 + 1 - (aRandom nextInt: 8)) - 1.
	kind = 1 ifTrue: [ ^ ones ].
	kind = 2 ifTrue: [ ^ ones + 1 ].
	kind = 3 ifTrue: [ ^ ones + (aRandom nextInt: 1000) ].
	kind = 4 ifTrue: [ ^ ((ones bitShift: (bytes * 4) negated) max: 1) bitShift: bytes * 4 ].
	^ (1 to: bytes) inject: 1 into: [ :sum :each | sum * 256 + (aRandom nextInt: 256) - 1 ]
]

{ #category : #tests }
LongArithmeticTest >> testProductsAndQuotientsInPieces [
	| random |
	random := Random seed: 11.
	#(200 1000 5000) do: [ :mostWork | | arithmetic |
		arithmetic := CountedLongArithmetic mostWork: mostWork.
		400 timesRepeat: [ | a b |
			a := self naturalOf: (random nextInt: 300) from: random.
			b := self naturalOf: (random nextInt: 150) from: random.
			self
				assert: a * b equals: (arithmetic times: a by: b);
				assert: { a // b. a \\ b } equals: (arithmetic divide: a by: b);
				assert: { b. 0 } equals: (arithmetic divide: a * b by: a);
				assert: { b - 1. a - 1 } equals: (arithmetic divide: a * b - 1 by: a) ].
		self assert: arithmetic largest <= mostWork ]
]

{ #category : #tests }
LongArithmeticTest >> testPowers [
	| arithmetic |
	arithmetic := CountedLongArithmetic mostWork: 200.
	#(0 1 2 3 17 324 1000 1001) do: [ :exponent |
		self assert: (10 raisedTo: exponent) equals: (arithmetic raise: 10 to: exponent) ].
	self assert: arithmetic largest <= 200
]

{ #category : #tests }
LongArithmeticTest >> testNoStepOfALongNumberIsLong [
	"Around a hundred thousand digits and three times as many: no product or quotient is above the bound,
	and the work that is counted is at least that of the longest product or quotient, half the number by
	half of it, so that nothing long is done beside the count."
	#(100000 300000) do: [ :count | | value reading printing half |
		value := 7 * ((10 raisedTo: count) - 1) // 9.
		half := value basicSize // 4.
		reading := CountedLongArithmetic new.
		self assert: value equals: (reading base: 10 digits: count at: [ :index | 7 ]).
		self assert: reading largest <= LongArithmetic new mostWork.
		self assert: reading sum > (half * half).
		printing := CountedLongArithmetic new.
		self
			assert: (String new: count withAll: $7)
			equals: (String streamContents: [ :out | printing print: value on: out base: 10 ]).
		self assert: printing largest <= LongArithmetic new mostWork.
		self assert: printing sum > (half * half) ]
]

{ #category : #tests }
LongArithmeticTest >> testTheBoundIsSomeMilliseconds [
	"Four million steps of one limb by one limb: what a collection waits for, and a cancellation."
	self assert: LongArithmetic new mostWork <= (4194304 * 4 * 4)
]
