"The effects row of §34.3 for observations (spec §16.6, §4.11.5, §9.8.5; ADR-019 G, H.1–H.2, Q.1):
inside a transaction an observation of another execution's outcome is refused before effect
even when the producer has already finished (F-34.3-111), while outside each observation behaves
as at stage 2. A skeleton of WS-D5's round 1: it skips until WS-T1.3 (the effect gate)."
Class {
	#name : #ConformanceTransactionEffectTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #tests }
ConformanceTransactionEffectTest >> testObservingTerminalProducersIsRefusedInsideATransaction [
	<conforms: 'F-34.3-111'>
	| succeeded failed task receiver refusals |
	"§34.3 'transactional rejection even for an already-terminal producer' (§16.6: 'External
	waits remain forbidden even when the target has already completed'; §4.11.5: refusal
	'including when the operation would otherwise complete immediately'; ADR-019 G, H.1): a
	future that succeeded, one that failed, a finished task and a ready transfer receiver exist
	before the transaction. Inside it value, join, exception and awaitOutcome on both futures,
	cancel of the finished task and claim on the ready receiver each signal
	TransactionEffectError before any effect, and the transaction, which handles each, commits.
	Outside each behaves as at stage 2: the succeeded future answers 42, the failed one signals
	its failure, the outcomes are data, cancelling the finished task is a no-op, and the
	receiver, still ready, is claimed once."
	self skip: 'needs WS-T1.3 (ADR-019 R)'.
	succeeded := [ 42 ] future.
	failed := [ Error signal: 'failed111' ] future.
	task := Task execute: [ 7 ].
	receiver := TransferReceiver new.
	[ TransferResult build: [ Array with: #unit111 ] ] futureTransferTo: receiver.
	self assert: 42 equals: succeeded value.
	self assert: 'failed111' equals: ([ failed value. nil ] on: Error do: [ :e | e return: e messageText ]).
	self assert: 7 equals: task observation value.
	self waitUntil: [ receiver state == #ready ].
	refusals := Transaction atomic: [
		{ [ succeeded value ]. [ succeeded join ]. [ succeeded exception ]. [ succeeded awaitOutcome ].
		  [ failed value ]. [ failed join ]. [ failed exception ]. [ failed awaitOutcome ].
		  [ task cancel ]. [ receiver claim ] }
			collect: [ :each | ConformanceTransactionCase faultOf: each ] ].
	self assert: 10 equals: refusals size.
	self assert: (refusals allSatisfy: [ :each | each == #TransactionEffectError ]).
	self assert: #ready equals: receiver state.
	self assert: 42 equals: succeeded value.
	self assert: 42 equals: succeeded join.
	self assert: succeeded exception isNil.
	self assert: succeeded awaitOutcome isSucceeded.
	self should: [ failed value ] raise: Error.
	self assert: failed exception notNil.
	self assert: failed awaitOutcome isFailed.
	task cancel.
	self assert: task observation isCompleted.
	self assert: #unit111 equals: (receiver claim at: 1).
	self assert: receiver isClaimed
]
