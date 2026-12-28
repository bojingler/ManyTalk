"LongArithmetic's products and quotients are those of the primitives, and none that it asks for is
longer than its mostWork, however long the number is that a text writes. That goes by counting and
not by the clock (CountedLongArithmetic). It makes Integers and blocks alone on its way, so it does its
work under any region."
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

{ #category : #private }
LongArithmeticTest >> stepsOf: aBlock [
	"The largest work that a CountedLongArithmetic tells of while aBlock runs -> the sum."
	| var largest var sum |
	largest := 0.
	sum := 0.
	aBlock on: LongArithmeticStep do: [ :step |
		largest := largest max: step work.
		sum := sum + step work.
		step resume: nil ].
	^ largest -> sum
]

{ #category : #tests }
LongArithmeticTest >> testProductsAndQuotientsInPieces [
	| random both steps |
	random := Random seed: 11.
	both := [ :quotient :rest | quotient -> rest ].
	steps := self stepsOf: [
		600 timesRepeat: [ | a b |
			a := self naturalOf: (random nextInt: 300) from: random.
			b := self naturalOf: (random nextInt: 150) from: random.
			self
				assert: a * b equals: (ShortStepsLongArithmetic times: a by: b);
				assert: a // b -> (a \\ b) equals: (ShortStepsLongArithmetic divide: a by: b into: both);
				assert: b -> 0 equals: (ShortStepsLongArithmetic divide: a * b by: a into: both);
				assert: b - 1 -> (a - 1) equals: (ShortStepsLongArithmetic divide: a * b - 1 by: a into: both) ] ].
	self assert: steps key <= 200.
	self assert: steps value > 100000
]

{ #category : #tests }
LongArithmeticTest >> testNoStepOfALongNumberIsLong [
	"Around a hundred thousand digits and three times as many: no product or quotient is above the bound,
	and the work that is told is at least that of the longest product or quotient, half the number by
	half of it, so that nothing long is done beside it."
	#(100000 300000) do: [ :count | | value reading printing half |
		value := 7 * ((10 raisedTo: count) - 1) // 9.
		half := value basicSize // 4.
		reading := self stepsOf: [
			self assert: value equals: (CountedLongArithmetic base: 10 digits: count at: [ :index | 7 ]) ].
		self assert: reading key <= LongArithmetic mostWork.
		self assert: reading value > (half * half).
		printing := self stepsOf: [
			self
				assert: (String new: count withAll: $7)
				equals: (String streamContents: [ :out | CountedLongArithmetic print: value on: out base: 10 ]) ].
		self assert: printing key <= LongArithmetic mostWork.
		self assert: printing value > (half * half) ]
]

{ #category : #tests }
LongArithmeticTest >> testTheBoundIsSomeMilliseconds [
	"Four million steps of one limb by one limb: what a collection waits for, and a cancellation."
	self assert: LongArithmetic mostWork <= (4194304 * 4 * 4)
]

{ #category : #tests }
LongArithmeticTest >> testTheDigitsAreAskedForInTheirOrder [
	"Each once, so that a stream can give them, whether they are read one by one, in groups or by halves."
	#(1 18 19 36 37 1152 1153 2304 2305 5000) do: [ :count | | var next value |
		next := 0.
		value := Integer base: 10 digits: count at: [ :index |
			next := next + 1.
			self assert: next equals: index.
			index \\ 10 ].
		self assert: count equals: next.
		self assert: ((1 to: count) inject: 0 into: [ :sum :index | sum * 10 + (index \\ 10) ]) equals: value ]
]

{ #category : #fixture }
LongArithmeticTest class >> readings [
	"Texts of few and of many digits: name. digits. what they denote. a block that reads them and needs no
	more than the text for it. The streams and the parts are made before."
	| readings |
	readings := OrderedCollection new.
	#(1 10 18 19 37 400 1153 40000) do: [ :count | | digits value stream parts exponent hex |
		digits := String new: count withAll: $7.
		value := (10 raisedTo: count) - 1 // 9 * 7.
		stream := ReadStream on: digits , ' rest'.
		parts := NumberParts parse: digits.
		exponent := NumberParts parse: digits , 'e5'.
		hex := NumberParts parse: '16r' , digits.
		readings
			add: { 'asInteger'. count. value. [ digits asInteger ] };
			add: { 'readFrom:'. count. value. [ Integer readFrom: stream ] };
			add: { 'integerValue'. count. value. [ parts integerValue ] };
			add: { 'with an exponent'. count. value * 100000. [ exponent integerValue ] };
			add: { 'in base 16'. count. (16 raisedTo: count) - 1 // 15 * 7. [ hex integerValue ] } ].
	^ readings
]

{ #category : #fixture }
LongArithmeticTest class >> wrongIn: aPlace [
	"The readings that answer something else when aPlace evaluates them, as a text: empty if all are right.
	aPlace takes a block, evaluates it where the process may allocate nothing, and leaves the place."
	| readings answers refused |
	readings := self readings.
	answers := Array new: readings size.
	refused := Array new: 1.
	aPlace value: [
		refused at: 1 put: ([ Array new: 100. false ] on: Error do: [ :e | e return: true ]).
		readings doWithIndex: [ :each :index |
			answers at: index put: ([ (each at: 4) value ] on: Error do: [ :e | e return: e class name ]) ] ].
	^ String streamContents: [ :out |
		(refused at: 1) ifFalse: [ out nextPutAll: 'the place admits an allocation; ' ].
		readings doWithIndex: [ :each :index |
			(each at: 3) = (answers at: index) ifFalse: [
				out nextPutAll: (each at: 1); nextPutAll: ' of '; print: (each at: 2); nextPutAll: ' digits; ' ] ] ]
]

{ #category : #tests }
LongArithmeticTest >> testANumberIsReadUnderASealedRegion [
	"§4.12.2: a region that refuses every allocation refuses no value."
	| region |
	region := OwnedRegion create.
	self
		assert: ''
		equals: (self class wrongIn: [ :body |
			region allocateDuring: [ | unit |
				unit := TransferUnit define: region.
				body value.
				unit unseal ] ])
]

{ #category : #tests }
LongArithmeticTest >> testANumberIsReadUnderALentRegion [
	"§4.12.2: the same while another execution has borrowed the selected region, to write or to read."
	{ [ :whole | BorrowRequest exclusive: whole ]. [ :whole | BorrowRequest readOnly: whole ] } do: [ :requestFor | | region gate |
		region := SharedRegion create.
		gate := (SharedStorage managedSize: 2 initial: 0) readWrite.
		TaskScope run: [ :scope |
			scope
				fork: [ gate at: 1 put: 1. [ (gate at: 2) = 1 ] whileFalse: [ Processor yield ] ]
				under: (requestFor value: region control wholeRegionFootprint).
			[ (gate at: 1) = 1 ] whileFalse: [ Processor yield ].
			[ self assert: '' equals: (self class wrongIn: [ :body | region allocateDuring: body ]) ]
				ensure: [ gate at: 2 put: 1 ] ] ]
]

{ #category : #tests }
LongArithmeticTest >> testANumberIsReadUnderALeaseWithoutRoom [
	"§4.21: a lease whose quota is used up refuses the next allocation, and no value."
	| region wrong |
	region := OwnedRegion create.
	wrong := TaskScope run: [ :scope |
		(scope
			fork: [ :authority | | lease |
				lease := authority allocationNamed: #growth.
				[ [ true ] whileTrue: [ lease allocateDuring: [ Array new: 0 ] ] ] on: Error do: [ :e | e return: nil ].
				LongArithmeticTest wrongIn: [ :body | lease allocateDuring: body ] ]
			under: ((AllocationRequest into: region named: #growth) withQuota: 100) , AllocationRequest private) value ].
	self assert: '' equals: wrong
]
