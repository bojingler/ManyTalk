"Others beside a large commit: a small transaction (§16.8.2; ADR-019 B.9) and processes that are cancelled
(§8.2). In a class of their own, since they allocate so much that a run with a collection at every thousandth
allocation makes some 200 of them for these two, and the release gate repeats the Conformance- classes over
hundreds of seeds. The transactions are ConformanceRetryTest's."
Class {
	#name : #LargeCommitTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
LargeCommitTest >> testASmallTransactionLosesFewAttemptsToALargeCommit [
	"§16.8.2: a small transaction writes one slot that a large one writes, too, over and over. Its commit
	gives way to the large one, which is older, and is tried again when that one has ended. So one large
	commit costs it one attempt. Tried again at once it lost 32 of them to a single commit of 300,000
	slots, ran alone then, and all others stood still until the large one was over (ADR-019 B.9). This
	test is a small one; `one_hold_costs_a_transaction_one_attempt_however_long_it_lasts` in
	mt-authority keeps the hold for as long as it takes."
	| size slots done small |
	size := ConformanceRetryTest manySlots.
	slots := SharedRegion create allocateDuring: [ Array new: size withAll: 0 ].
	done := SharedStorage size: 1 initial: 0.
	small := (3 to: 4) collect: [ :k |
		Task execute: [ ConformanceRetryTest writeSlot: k of: slots until: done ] ].
	10 timesRepeat: [ ConformanceRetryTest write: size slotsOf: slots ].
	done at: 1 put: 1.
	small do: [ :each | self assert: each observation value < 16 ]
]

{ #category : #tests }
LargeCommitTest >> testACancelledProcessThatWaitsForALargeCommitEnds [
	"§8.2: a process that waits for a large commit is cancelled like any other. The request is delivered
	at its next scheduling safe point, which comes after the access. Twenty processes read, write or
	commit without an end, and are cancelled one by one while the large transaction runs. Writes to an
	Array of the test's own fill the time between two of them, since the large commit holds up every
	access to a shared one."
	| size slots workers large own |
	size := ConformanceRetryTest manySlots.
	slots := SharedRegion create allocateDuring: [ Array new: size withAll: 0 ].
	workers := (1 to: 20) collect: [ :k |
		Task execute: [ ConformanceRetryTest accessForEver: k of: slots ] ].
	large := Task execute: [ ConformanceRetryTest write: size slotsOf: slots ].
	own := Array new: 1.
	workers do: [ :each |
		1 to: size // 4 do: [ :i | own at: 1 put: i ].
		each cancel ].
	self assert: #ok equals: large observation value.
	workers do: [ :each | self assert: each awaitOutcome isCancelled ].
	self assert: 0 equals: (slots at: size)
]
