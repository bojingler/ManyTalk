"The effects row of §34.3 for observations (spec §16.6, §4.11.5, §9.8.5; ADR-019 G, H.1–H.2, Q.1):
inside a transaction an observation of another execution's outcome is refused before effect
even when the producer has already finished (F-34.3-111), while outside each observation behaves
as at stage 2; so are task scopes: entering one, and a fork into, a join and a cancellation of one
entered outside (F-34.3-582). Written by WS-D5 in its round 1; it runs since WS-T1.3 (the effect gate)."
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

{ #category : #tests }
ConformanceTransactionEffectTest >> testTaskScopesAreRefusedInsideATransaction [
	<conforms: 'F-34.3-582'>
	| ran flag entered |
	"§34.3 'entering a task scope inside a transaction, and a fork into, a join of, and a cancellation
	of a scope that was entered outside it, each signaling TransactionEffectError before effect, with
	no scope and no child established and the outer scope unchanged' (§10.6, §16.6): the outer scope
	has a child at work. Each refusal says that there is no task scope there; no block runs, the runtime counts no scope and no
	child more, and the transaction commits. The scope is open and not cancelled afterwards: it
	accepts a fork, its join waits for both children, and each has its result."
	ran := self newFlag.
	flag := self newFlag.
	entered := self newFlag.
	TaskScope run: [ :scope |
		| child later texts before |
		child := scope fork: [ entered at: 1 put: 1. ConformanceTransactionCase waitForFlag: flag. #worked ].
		self waitUntil: [ (entered at: 1) = 1 ].
		before := RuntimeDiagnostics ledgerCounts.
		texts := Transaction atomic: [
			{ [ TaskScope run: [ :inner | ran at: 1 put: 1 ] ].
			  [ scope fork: [ ran at: 1 put: 2 ] ].
			  [ scope forkAll: { [ ran at: 1 put: 3 ] } ].
			  [ scope join ].
			  [ scope cancel ] }
				collect: [ :each | [ each value. #accepted ] on: TransactionEffectError do: [ :e | e return: e messageText ] ] ].
		texts do: [ :each | self assert: (each includesSubstring: 'there is no task scope there') ].
		self assert: (before at: 1) equals: (RuntimeDiagnostics ledgerCounts at: 1).
		self assert: (before at: 13) equals: (RuntimeDiagnostics ledgerCounts at: 13).
		self assert: #open equals: scope state.
		self deny: scope isCancelled.
		later := scope fork: [ #later ].
		flag at: 1 put: 1.
		scope join.
		self assert: #worked equals: child value.
		self assert: #later equals: later value ].
	self assert: 0 equals: (ran at: 1)
]
