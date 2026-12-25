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
