"Conformance tests of the stage-5 exhaustion rows (spec §27.6.10 row 3, §34.3 'reporting
exhaustion preserving rollback and settlement', §19.8, §19.11.11, §27.6.4; ADR-019 L.7, B.4,
Q.1): an allocation failing while an abort's failure is encoded, or while it is reconstructed
after the rollback, leaves the rollback complete — owned and shared state back at their entry
values — and delivers the TransactionFailure the process reserved at the transaction's entry,
filled without allocating (#encodingExhaustion, #reconstructionExhaustion; X-27.6.10-03,
F-34.3-184), and the process goes on and later settles normally; an entry whose reservation
cannot be allocated signals ResourceExhausted before any effect, no attempt begun (F-34.3-184).
The fault operations are ADR-019 A.3's (#failureEncode, #failureReconstruct, #attemptEntry). At
stage 5 the settlement the rows preserve is the process's own: children inside an attempt, whose
settlement under exhaustion the rows also cover, are M6's, which adds those legs here (L.8).

As in ConformanceExhaustionTest every scenario runs under RuntimeFaultInjection
failAt:class:operation:nth:during: and asserts that the governor fired; without the cargo feature
fault-injection the tests skip ('needs feature fault-injection'). Written by WS-D5's round 1: they
run since WS-X1.1 (export, reconstruction and the reservation) merged after WS-T1.2, whose TL2
lets the encoding and reconstruction legs' attempts write a shared cell."
Class {
	#name : #ConformanceTransactionExhaustionTest,
	#superclass : #TestCase,
	#category : 'Conformance-Exhaustion'
}

{ #category : #tasks }
ConformanceTransactionExhaustionTest class >> enterWithoutReservationLog: aLog [
	"F-34.3-184's entry leg, a fresh task whose first transaction must reserve its
	TransactionFailure: log what the refused entry answered, the owned state after it and what a
	second transaction answers."
	| owned outcome |
	owned := Array with: #entry.
	outcome := [ Transaction atomic: [
			Checkpoint reach: #ranWithoutReservation184.
			owned at: 1 put: #tentative.
			#ran ] ]
		on: ResourceExhausted
		do: [ :e | e return: #exhausted ].
	aLog at: 1 put: outcome.
	aLog at: 2 put: (owned at: 1).
	aLog at: 3 put: (Transaction atomic: [ #committed ]).
	^ #settled
]

{ #category : #injecting }
ConformanceTransactionExhaustionTest >> failAt: pointSymbol class: classSymbol operation: operationSymbol during: aBlock [
	"Run aBlock with the governor of RuntimeFaultInjection installed (nth: 1); answer true when it
	fired, skip the test when the image has no fault hook (the primitive answers #notAvailable),
	and fail the test when the injection point was never reached."
	| fired |
	fired := RuntimeFaultInjection failAt: pointSymbol class: classSymbol operation: operationSymbol nth: 1 during: aBlock.
	fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
	self
		assert: fired == true
		description: 'the injection point ', pointSymbol printString, ' of ', operationSymbol printString, ' was never reached'.
	^ true
]

{ #category : #notes }
ConformanceTransactionExhaustionTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #fixture }
ConformanceTransactionExhaustionTest >> abortUnderInjectionAt: operationSymbol [
	"Write an owned Array and a shared cell inside a transaction that then aborts with an Error,
	with the first reporting allocation of operationSymbol failing; answer { the failure the
	outside handler received. the Array's cell. the shared cell. what a later transaction
	answers }, the two cells as the abort left them, read before the later transaction writes the
	Array's (WS-X1.1: the cells were read after it, so the owned one held #later)."
	| owned shared var failure afterAbort later |
	owned := Array with: #entry.
	shared := SharedStorage size: 1 initial: #entry.
	failure := nil.
	self failAt: #duringFailureEncoding class: #reporting operation: operationSymbol during: [
		failure := [ Transaction atomic: [
				owned at: 1 put: #tentative.
				shared at: 1 put: #tentative.
				Error signal: 'reporting exhausted' ] ]
			on: TransactionFailure
			do: [ :e | e return: e ] ].
	afterAbort := { owned at: 1. shared at: 1 }.
	later := Transaction atomic: [ owned at: 1 put: #later. #continued ].
	^ { failure. afterAbort at: 1. afterAbort at: 2. later }
]

{ #category : #fixture }
ConformanceTransactionExhaustionTest >> assertReservedFailure: aResult reason: aSymbol [
	"The common assertions of the two legs: the reserved TransactionFailure — the reason, the
	exception's tag, its origin, the packed minimal record and no description, so no rejected
	reference is kept (§27.6.4, §19.11.11) —, the owned and shared state back at their entry
	values, and the process going on: a later transaction reserves anew and commits."
	| failure |
	failure := aResult at: 1.
	self assert: (failure isKindOf: TransactionFailure).
	self assert: aSymbol equals: failure reason.
	self assert: #Error equals: failure tag.
	self assert: #error equals: failure origin.
	self assert: failure description isNil.
	self assert: failure minimal notNil.
	self assert: #entry equals: (aResult at: 2).
	self assert: #entry equals: (aResult at: 3).
	self assert: #continued equals: (aResult at: 4)
]

{ #category : #tests }
ConformanceTransactionExhaustionTest >> testEncodingExhaustionDeliversTheReservedFailure [
	<conforms: 'X-27.6.10-03'>
	<conforms: 'F-34.3-184'>
	"§27.6.10 row 3 'During failure encoding or reconstruction → Correct rollback and settlement;
	minimal safe failure without rejected references', the encoding (§34.3 'reporting exhaustion
	preserving rollback and settlement'; ADR-019 L.7, the fault (#duringFailureEncoding,
	#reporting, #failureEncode)): an attempt writes an owned Array and a shared cell and signals
	an Error; the encoding's first allocation fails. The rollback completes regardless — it
	allocates nothing — and the outside handler receives the reserved TransactionFailure, reason
	#encodingExhaustion; the process goes on."
	self assertReservedFailure: (self abortUnderInjectionAt: #failureEncode) reason: #encodingExhaustion
]

{ #category : #tests }
ConformanceTransactionExhaustionTest >> testReconstructionExhaustionDeliversTheReservedFailure [
	<conforms: 'X-27.6.10-03'>
	<conforms: 'F-34.3-184'>
	"§27.6.10 row 3, the reconstruction (ADR-019 L.4, L.7, the fault (#duringFailureEncoding,
	#reporting, #failureReconstruct)): the same abort with the reconstruction's first allocation
	failing after the rollback: the receiving domain gets the reserved TransactionFailure, reason
	#reconstructionExhaustion, and the state is back at its entry values."
	self assertReservedFailure: (self abortUnderInjectionAt: #failureReconstruct) reason: #reconstructionExhaustion
]

{ #category : #tests }
ConformanceTransactionExhaustionTest >> testAnEntryWithoutItsReservationIsRefusedBeforeEffect [
	<conforms: 'F-34.3-184'>
	| log var task |
	"§34.3 'reporting exhaustion preserving rollback and settlement', the entry (ADR-019 B.4 step 1,
	L.7, the fault (#beforeCompoundAcceptance, #reporting, #attemptEntry)): a fresh task, whose
	first transaction must reserve its receiving domain's TransactionFailure, enters Transaction
	atomic: while that allocation fails: atomic: signals ResourceExhausted before any effect —
	no attempt began (no #atomicEntered for it, the block never ran) and the owned state is
	untouched —; the task goes on, its next transaction reserves and commits, and it settles
	normally."
	log := SharedStorage size: 3 initial: nil.
	task := nil.
	self failAt: #beforeCompoundAcceptance class: #reporting operation: #attemptEntry during: [
		task := Task execute: [ ConformanceTransactionExhaustionTest enterWithoutReservationLog: log ].
		task observation value ].
	self assert: #settled equals: task observation value.
	self assert: { #exhausted. #entry. #committed } equals: { log at: 1. log at: 2. log at: 3 }.
	self assert: 0 equals: (self arrivalsAt: #ranWithoutReservation184).
	self assert: 1 equals: (self arrivalsAt: #atomicEntered)
]
