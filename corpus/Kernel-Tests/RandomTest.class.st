"Random (slice WS-L1a; decision 4 of the library audit): the golden values of Random seed: 42 and
of two other seeds, computed independently of the image from the class comment's definition
(xoshiro128** 1.1 with fmix32 seeding), which every platform and both executors must answer; the
ranges of next and nextInt:; the state rolled back with an aborted attempt and kept by a committed
one (§17.4); Random new refused inside a transaction (§30.1, §30.4); the default generator seeded
at the test's first use from the run's seed, and atRandom and shuffled drawn from it."
Class {
	#name : #RandomTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
RandomTest >> testSeed42AnswersTheGoldenValues [
	"The cross-platform golden test: the first outputs, Floats and dice of Random seed: 42."
	| var random |
	random := Random seed: 42.
	self assert: #(2837322924 544945897 479756282 3500138142) asArray equals: ((1 to: 4) collect: [ :each | random nextWord ]) asArray.
	random := Random seed: 42.
	self assert: #(0.6606157208001621 0.1117019639532224 0.0791056456144914) asArray equals: (random next: 3).
	random := Random seed: 42.
	self assert: #(1 2 3 1 1 1 5 5 1 3) asArray equals: ((1 to: 10) collect: [ :each | random nextInt: 6 ]) asArray.
	random := Random seed: 42.
	self assert: #(739279320810 1077241962143) asArray equals: ((1 to: 2) collect: [ :each | random nextInt: (1 bitShift: 40) ]) asArray
]

{ #category : #tests }
RandomTest >> testSeedsBeyond32BitsAndNegativeSeeds [
	"A seed's low 64 bits in two's complement make the state."
	| var random |
	random := Random seed: -1.
	self assert: #(73361142 3757388958) asArray equals: { random nextWord. random nextWord }.
	random := Random seed: ((1 bitShift: 70) bitOr: 5).
	self assert: #(3616982058 3568987857) asArray equals: { random nextWord. random nextWord }.
	"A --seed of 2^62 or more is a LargeInteger (schedulerSeed; the review of slice WS-L1a), whose
	low 64 bits TestCase's seeding takes as any seed's."
	self assert: ((Random seed: (1 bitShift: 64) + 7) next: 3) equals: ((Random seed: 7) next: 3).
	self assert: ((Random seedDefault: (1 bitShift: 63) + 1) next between: 0.0 and: 1.0)
]

{ #category : #tests }
RandomTest >> testSeedRestartsTheSequence [
	| random first |
	random := Random seed: 2024.
	first := random next: 5.
	self assert: first equals: ((Random seed: 2024) next: 5).
	random seed: 2024.
	self assert: first equals: (random next: 5).
	self deny: first = ((Random seed: 2025) next: 5)
]

{ #category : #tests }
RandomTest >> testNextStaysInTheUnitInterval [
	| random |
	random := Random seed: 3.
	1000 timesRepeat: [
		| value |
		value := random next.
		self assert: value isFloat.
		self assert: (value >= 0.0 and: [ value < 1.0 ]) ]
]

{ #category : #tests }
RandomTest >> testNextIntStaysInItsRange [
	| random seen |
	random := Random seed: 5.
	seen := Set new.
	300 timesRepeat: [ seen add: (random nextInt: 3) ].
	self assert: 3 equals: seen size.
	self assert: (#(1 2 3) allSatisfy: [ :each | seen includes: each ]).
	self assert: 1 equals: (random nextInt: 1).
	self should: [ random nextInt: 0 ] raise: InvalidArgument.
	self should: [ random nextInt: 2.5 ] raise: InvalidArgument
]

{ #category : #tests }
RandomTest >> testAnAbortedAttemptRollsTheStateBack [
	"§17.4: the draws of an aborted attempt are undone with its other writes."
	| random |
	random := Random seed: 11.
	[ Transaction atomic: [ random next. random next. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: (Random seed: 11) next equals: random next
]

{ #category : #tests }
RandomTest >> testACommittedAttemptKeepsTheDraws [
	| random reference |
	random := Random seed: 11.
	reference := Random seed: 11.
	Transaction atomic: [ random next ].
	reference next.
	self assert: reference next equals: random next
]

{ #category : #tests }
RandomTest >> testNewIsRefusedInATransaction [
	"§30.1, §30.4: the entropy is an external effect, refused before any effect."
	self should: [ Transaction atomic: [ Random new ] ] raise: TransactionEffectError
]

{ #category : #tests }
RandomTest >> testNewDrawsFromTheSystemsEntropy [
	| value |
	value := Random new next.
	self assert: (value >= 0.0 and: [ value < 1.0 ])
]

{ #category : #tests }
RandomTest >> testTheDefaultIsSeededFromTheRunsSeed [
	"The test's first use makes the process's default generator from the run's seed (TestCase >>
	runCase on the stack: Random class >> newDefault)."
	| draws random |
	self assert: (Random seed: RuntimeDiagnostics seed) next equals: Random default next.
	Random seedDefault: 99.
	draws := (1 to: 5) collect: [ :each | 100 atRandom ].
	Random seedDefault: 99.
	self assert: draws equals: ((1 to: 5) collect: [ :each | 100 atRandom ]).
	random := Random seed: 99.
	self assert: draws asArray equals: ((1 to: 5) collect: [ :each | 100 atRandom: random ]) asArray.
	Random seedDefault: 7.
	self assert: #(1 88 50 29 28) asArray equals: ((1 to: 5) collect: [ :each | 100 atRandom ]) asArray
]

{ #category : #tests }
RandomTest >> testAtRandomAndShuffled [
	| shuffled |
	self assert: 10 equals: (#(10 20 30) atRandom: (Random seed: 42)).
	self assert: 'lehol' equals: ('hello' shuffledBy: (Random seed: 1)).
	self assert: #(4 7 9 8 6 1 10 3 2 5) asArray equals: ((1 to: 10) shuffledBy: (Random seed: 42)).
	self assert: #(4 7 9 8 6 1 10 3 2 5) asArray equals: ((1 to: 10) asOrderedCollection shuffledBy: (Random seed: 42)) asArray.
	shuffled := #(1 2 3 4 5) shuffled.
	self assert: #(1 2 3 4 5) asArray equals: (shuffled asArray sorted: [ :a :b | a <= b ]).
	self assert: (#(1 2 3) includes: #(1 2 3) atRandom).
	self assert: ((1 to: 6) includes: 6 atRandom).
	self should: [ #() atRandom ] raise: Error
]
