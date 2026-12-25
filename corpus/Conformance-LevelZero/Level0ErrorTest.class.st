"A fatal error of the continuation while an attempt lives (spec §21.4, §25.4; ADR-022 C.8 as
amended), under both forms of the flag and both executors. A fatal error ends its process; here it
is an allocation whose element count is beyond the limit. While an attempt lives it may be an error
the reference execution never comes to: the send the attempt runs may signal, and then the
statements after it are not executed. So the continuation goes back to the earliest live send, which
runs inline, and only an error met with no attempt live ends the process. Checks beside the matrix,
no rows. mt-interp's tests/level0.rs has the errors that are met once and not again."
Class {
	#name : #Level0ErrorTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
Level0ErrorTest class >> refusedBeforeTheLimit [
	"A copy past the end, which signals, before an allocation beyond the limit: the handler's
	answer. The Array comes first, the task's first allocation: a process issues an attempt only
	once its home region exists (ADR-022 C.1 item 3)."
	Array new: 1.
	^ [ 'abc' copyFrom: 5 to: 9. (Array new: SmallInteger maxVal) size ]
		on: SubscriptOutOfBounds
		do: [ :e | e return: #refused ]
]

{ #category : #bodies }
Level0ErrorTest class >> refusedBeforeTheLimitUnder: aLease [
	"refusedBeforeTheLimit, its allocations under aLease: ten words, and those beyond the limit."
	^ [ 'abc' copyFrom: 5 to: 9.
		aLease allocateDuring: [ Array new: 8. (Array new: SmallInteger maxVal) size ] ]
		on: SubscriptOutOfBounds
		do: [ :e | e return: #refused ]
]

{ #category : #bodies }
Level0ErrorTest class >> refusedBeforeTenWords [
	"refusedBeforeTheLimit without its first Array, and with ten words before those beyond the limit."
	^ [ 'abc' copyFrom: 5 to: 9. Array new: 8. (Array new: SmallInteger maxVal) size ]
		on: SubscriptOutOfBounds
		do: [ :e | e return: #refused ]
]

{ #category : #bodies }
Level0ErrorTest class >> refusedAlone [
	"What the reference execution does of refusedBeforeTenWords: the copy alone."
	^ [ 'abc' copyFrom: 5 to: 9 ] on: SubscriptOutOfBounds do: [ :e | e return: #refused ]
]

{ #category : #bodies }
Level0ErrorTest class >> roomUnder: aLease [
	"How many Arrays of ten words the quota of aLease has room for, at most 200."
	1 to: 200 do: [ :i |
		[ aLease allocateDuring: [ Array new: 8 ] ]
			on: ResourceExhausted
			do: [ :e | ^ i - 1 ] ].
	^ 200
]

{ #category : #bodies }
Level0ErrorTest class >> countIn: aStorage thenBeyondTheLimit: anArray [
	"Counts once in aStorage, which other processes read, and once in an Array of its own, beside a
	pure send; answers their sum with that send's result, and then allocates beyond the limit."
	| f |
	f := Level0Fixture slowPure: 1.
	anArray at: 1 put: (anArray at: 1) + 1.
	aStorage at: 1 put: (aStorage at: 1) + (anArray at: 1).
	^ (Array new: SmallInteger maxVal) size + f
]

{ #category : #tests }
Level0ErrorTest >> testAnErrorAfterASendThatSignalsIsNotMet [
	| before answer after |
	"§25.4: the signal is raised where the send stands, so the allocation after it is never made.
	Before the amendment the allocation's error ended the task while the attempt that was to signal
	still lived."
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	answer := (Task execute: [ Level0ErrorTest refusedBeforeTheLimit ]) observation value.
	after := RuntimeDiagnostics levelZero.
	self assert: #refused equals: answer.
	self assert: (self delta: #rewinds from: before to: after) >= 1.
	self assert: 0 equals: (self count: #liveAttempts in: after)
]

{ #category : #support }
Level0ErrorTest >> roomWithAllocationsAfterTheCopy: aBoolean [
	"What a quota of 1000 words has room for (roomUnder:) once its holder has made ten copies that
	signal under the lease: the copies alone, or with allocations after each, which no reference
	execution comes to, and with ten such copies before it selects the lease. The predictor starts
	afresh before each: a copy that signalled is no candidate for a while."
	| region |
	region := OwnedRegion create.
	^ TaskScope run: [ :scope |
		(scope
			fork: [ :authority | | lease |
				lease := authority allocationNamed: #growth.
				Array new: 1.
				aBoolean ifTrue: [
					1 to: 10 do: [ :i |
						RuntimeDiagnostics resetLevelZeroPredictor.
						Level0ErrorTest refusedBeforeTheLimitUnder: lease ] ].
				lease allocateDuring: [
					1 to: 10 do: [ :i |
						RuntimeDiagnostics resetLevelZeroPredictor.
						aBoolean
							ifTrue: [ Level0ErrorTest refusedBeforeTenWords ]
							ifFalse: [ Level0ErrorTest refusedAlone ] ] ].
				Level0ErrorTest roomUnder: lease ]
			under: ((AllocationRequest into: region named: #growth) withQuota: 1000)
				, AllocationRequest private) value ]
]

{ #category : #tests }
Level0ErrorTest >> testAQuotaIsChargedNothingBesideALiveAttempt [
	| before expected room after |
	"§27.6.3, ADR-022 C.1 item 3: going back to a send returns no charge, so none may be made beside
	a live attempt. Before the lease is selected the copy is issued, and selecting is a barrier;
	under the lease no send is issued. So the quota has the room it has without the allocations
	after the copies. The copies' exceptions under the lease are charged in both."
	self requireLevelZero.
	expected := self roomWithAllocationsAfterTheCopy: false.
	self assert: (expected > 0 and: [ expected < 100 ]).
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	room := self roomWithAllocationsAfterTheCopy: true.
	after := RuntimeDiagnostics levelZero.
	self assert: expected equals: room.
	self assert: (self delta: #attempts from: before to: after) >= 1.
	self assert: 0 equals: (self count: #liveAttempts in: after)
]

{ #category : #tests }
Level0ErrorTest >> testAnErrorOfTheProgramStandsAfterWhatItWrote [
	| storage outcome |
	"§21.4: the error the reference execution meets ends the process under the flag too, and what the
	process wrote before it is there, once. Before the amendment, under broader Level 0, the write was
	still in the chain's buffer when the error came and went with the process."
	self requireLevelZero.
	self forgetPredictions.
	storage := SharedStorage size: 1 initial: 0.
	outcome := (Task execute: [
		Level0ErrorTest countIn: storage thenBeyondTheLimit: (Array with: 0) ]) awaitOutcome.
	self assert: outcome isFailed.
	self assert: outcome failureDescription isMinimal.
	self assert: #vmFault equals: outcome failureDescription reason.
	self assert: 1 equals: (storage at: 1)
]
