"Corpus idiom (slice A13; not one of spec §33.6's examples): work over a receiver in another
process. The first thing a Smalltalk programmer types,

	[ self compute ] future

fails for nearly every receiver: lexical self is an immutable binding to the receiver with no
boundary exemption (§6.8.4), and an identity object is owned by the process or actor that made it,
so it may not cross into another process (§6.8.7). The compiler warns about it — the block of a
boundary operation (future, Task execute:, Generator on:, asSafeCallable, fork:, parallelCollect:
and the other methods declaring <boundaryBlock:kind:>) that captures self of an identity class,
written or through an instance variable, or a var cell its plan does not snapshot — and the
run-time failure names the capture and the fix. The intended idioms:

1. Bind the values first. Temporaries are assign-once bindings (ADR-012); one bound to a value
crosses by copy: | amount | amount := balance. [ amount * 2 ] future
(ExampleSavings >> interestInBackgroundFor:).

2. Make the receiver an actor and send it requests: (savings request: #interestFor: with: 2)
value. Inside a turn, a future captures Actor current — the actor's reference — never self, the
actor-owned behaviour (ExampleSavings >> interestFor:into:).

3. Lend the receiver to structured work: allocate it in an explicit region and give a fork or a
parallel collection an under: plan that borrows the region; then the callbacks may capture self
(ExampleSavings >> interestsFor:under:).

Transferring owned inputs into an independent future needs an input-transfer facility (§6.8.7),
which ManyTalk does not have yet. Narrative: docs/understand/programming-model/work-over-a-receiver.md."
Class {
	#name : #ExampleWorkOverAReceiver,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
ExampleWorkOverAReceiver >> testTheReceiverItselfDoesNotCross [
	"The compiler warns before anything runs; the boundary rejects it before the future exists,
	naming self, its class and the fix."
	| savings warnings failure |
	savings := ExampleSavings balance: 1000 rate: 5.
	warnings := Compiler warningsFor: '[ balance * rate ] future' for: savings.
	self assert: warnings size equals: 1.
	self assert: ((warnings at: 1) includesSubstring: 'captures self (through balance and rate)').
	failure := [ Compiler evaluate: '[ self interestFor: 2 ] future' for: savings ]
		on: BoundaryViolation
		do: [ :e | e return: e messageText ].
	self assert: (failure includesSubstring: 'it captures self (an ExampleSavings)').
	self assert: (failure includesSubstring: 'bind the values the block needs')
]

{ #category : #examples }
ExampleWorkOverAReceiver >> testBindTheValuesFirst [
	| savings |
	savings := ExampleSavings balance: 1000 rate: 5.
	self assert: 100 equals: (savings interestInBackgroundFor: 2) value.
	self assert: #() asArray equals: (Compiler warningsFor: '| amount | amount := balance. [ amount * 2 ] future' for: savings)
]

{ #category : #examples }
ExampleWorkOverAReceiver >> testAskAnActorInstead [
	| control savings cell |
	control := Actor spawn: ExampleSavings with: (ActorSpec build: [ :spec | spec name: 'savings'; arguments: #(1000 5) ]).
	savings := control reference.
	self assert: 150 equals: (savings request: #interestFor: with: 3) value.
	cell := SharedStorage size: 1 initial: nil.
	self assert: #started equals: (savings request: #interestFor:into: with: 4 with: cell) value.
	[ (cell at: 1) isNil ] whileTrue: [ Processor yield ].
	self assert: 200 equals: (cell at: 1).
	control close
]

{ #category : #examples }
ExampleWorkOverAReceiver >> testLendTheStateToStructuredWork [
	| region savings |
	region := OwnedRegion create.
	savings := region allocateDuring: [ ExampleSavings balance: 1000 rate: 5 ].
	self
		assert: #(50 100 150) asArray
		equals: (savings interestsFor: #(1 2 3) under: (BorrowRequest readOnly: region control wholeRegionFootprint))
]
