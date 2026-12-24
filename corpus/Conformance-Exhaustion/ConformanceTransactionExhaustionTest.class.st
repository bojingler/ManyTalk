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
lets the encoding and reconstruction legs' attempts write a shared cell.

M6 adds the children's legs (ADR-020 F.5, F.6, R.3; ADR-019 L.8): the encoding and the
reconstruction failing at an atomicNested: layer's boundary deliver the layer's own reservation in
the enclosing attempt, which recovers and commits; a member's encoding failing gives its
aggregate entry a minimal record while its contribution is discarded and its grant returns; and
the entry of a layer whose reservation cannot be allocated (#nestedEntry) is ResourceExhausted
before any effect. WS-D6 wrote them in M6's round 1; they skipped until WS-T3.1 (the layers) or
WS-F4.1 and WS-A10.2 (members holding grants), with WS-X2.1 (each boundary's reservation in its
enclosing layer's chunks, the member's export), had merged, and skip, like the others, without the
cargo feature. The three layer legs run since WS-X2.1, the member's leg since WS-A10.2."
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
	<conforms: 'F-34.3-142'>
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
	<conforms: 'F-34.3-142'>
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

{ #category : #fixture }
ConformanceTransactionExhaustionTest >> layerAbortUnderInjectionAt: operationSymbol [
	"Inside Transaction atomic: an atomicNested: layer writes an owned Array and a shared cell and
	signals an Error, with the first reporting allocation of operationSymbol failing at the layer's
	boundary; the enclosing attempt's handler receives what the boundary delivered and the outer
	block writes a cell of its own and commits. Answer { the delivered failure. the Array's cell.
	the layer's shared cell. the outer block's cell }."
	| owned shared var outcome |
	owned := Array with: #entry.
	shared := SharedStorage size: 2 initial: #entry.
	outcome := nil.
	self failAt: #duringFailureEncoding class: #reporting operation: operationSymbol during: [
		outcome := Transaction atomic: [
			| failure |
			failure := [ Transaction atomicNested: [
					owned at: 1 put: #layer.
					shared at: 1 put: #layer.
					Error signal: 'the layer is exhausted' ] ]
				on: TransactionFailure
				do: [ :e | e return: e ].
			shared at: 2 put: #enclosing.
			failure ] ].
	^ { outcome. owned at: 1. shared at: 1. shared at: 2 }
]

{ #category : #fixture }
ConformanceTransactionExhaustionTest >> assertLayerReservation: aResult reason: aSymbol [
	"The layer legs' assertions: the enclosing attempt received the layer's reserved
	TransactionFailure — the reason, the Error's tag and origin, the packed minimal record, no
	description —, the layer's owned and shared writes are discarded, and the enclosing attempt
	recovered and committed its own write."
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
	self assert: #enclosing equals: (aResult at: 4)
]

{ #category : #tests }
ConformanceTransactionExhaustionTest >> testEncodingExhaustionAtALayerDeliversItsReservation [
	<conforms: 'X-27.6.10-03'>
	<conforms: 'F-34.3-142'>
	<conforms: 'F-34.3-184'>
	"§27.6.10 row 3 at a closed child's boundary (§20.14 'Failure', §34.3 'reporting exhaustion
	preserving rollback and settlement'; ADR-020 F.5, F.6, R.3; the fault (#duringFailureEncoding,
	#reporting, #failureEncode)): a layer writes an owned Array and a shared cell and signals an
	Error; the encoding's first allocation fails at the layer's boundary. The layer's rollback
	completes — nothing it wrote remains — and the enclosing attempt's handler receives the layer's
	own reservation, a TransactionFailure with #encodingExhaustion and no description; the
	enclosing attempt recovers, writes and commits."
	self assertLayerReservation: (self layerAbortUnderInjectionAt: #failureEncode) reason: #encodingExhaustion
]

{ #category : #tests }
ConformanceTransactionExhaustionTest >> testReconstructionExhaustionAtALayerDeliversItsReservation [
	<conforms: 'X-27.6.10-03'>
	<conforms: 'F-34.3-142'>
	<conforms: 'F-34.3-184'>
	"§27.6.10 row 3 at a closed child's boundary, the reconstruction (ADR-020 F.5, G.4, R.3; the
	fault (#duringFailureEncoding, #reporting, #failureReconstruct)): the same layer with the
	reconstruction's first allocation failing in the enclosing attempt after the layer's rollback:
	the enclosing attempt receives the layer's reservation with #reconstructionExhaustion, the
	layer's writes are gone, and the transaction commits."
	self assertLayerReservation: (self layerAbortUnderInjectionAt: #failureReconstruct) reason: #reconstructionExhaustion
]

{ #category : #tests }
ConformanceTransactionExhaustionTest >> testAMembersEncodingExhaustionLeavesAMinimalEntry [
	<conforms: 'X-27.6.10-03'>
	<conforms: 'F-34.3-142'>
	<conforms: 'F-34.3-184'>
	| control storage plan var outcome after |
	"§27.6.10 row 3 for a member (§27.6.6, §27.6.7, Companion §4.7; ADR-020 F.5's last paragraph,
	F.6, I.6, R.3; the fault (#duringFailureEncoding, #reporting, #failureEncode)): inside
	Transaction atomic: a member holding an exclusive transaction-local grant of a SharedStorage
	writes its cell and signals an Error, whose encoding's first allocation fails. The member
	settles with its minimal record at its establishment: the aggregate the parent's handler
	receives keeps the failure — input position 1 — with a #minimal entry and no rejected
	reference, the member's write is discarded, and its grant returned: after the commit the manager
	writes the cell."
	control := SharedStorage managedSize: 1 initial: #entry.
	storage := control readWrite.
	plan := BorrowRequest exclusiveEach: { control footprint }.
	outcome := nil.
	self failAt: #duringFailureEncoding class: #reporting operation: #failureEncode during: [
		outcome := Transaction atomic: [
			[ #(1) parallelDo: [ :i |
					storage at: 1 put: #member.
					Error signal: 'the member is exhausted' ]
				under: plan.
			  #noFailure ]
				on: CollectionFailure
				do: [ :failure | failure return: { failure positions asArray. (failure failures at: 1) isMinimal } ] ] ].
	self assert: { #(1) asArray. true } equals: outcome.
	self assert: #entry equals: (storage at: 1).
	after := [ storage at: 1 put: #manager. #ok ]
		on: Error
		do: [ :e | e return: e class name asSymbol ].
	self assert: #ok equals: after.
	self assert: #manager equals: (storage at: 1)
]

{ #category : #tests }
ConformanceTransactionExhaustionTest >> testALayersEntryWithoutItsReservationIsRefusedBeforeEffect [
	<conforms: 'F-34.3-184'>
	| owned var outcome |
	"§34.3 'reporting exhaustion preserving rollback and settlement', a layer's entry (ADR-020 F.5:
	'an entry that cannot reserve signals ResourceExhausted before any effect'; R.3; the fault
	(#beforeCompoundAcceptance, #reporting, #nestedEntry)): inside Transaction atomic: an
	atomicNested: entry whose reservation cannot be allocated signals ResourceExhausted before any
	effect — its block never ran, the owned Array is untouched — and the enclosing attempt handles
	it; its next atomicNested: reserves and runs, and the transaction commits."
	owned := Array with: #entry.
	outcome := nil.
	self failAt: #beforeCompoundAcceptance class: #reporting operation: #nestedEntry during: [
		outcome := Transaction atomic: [
			| refused again |
			refused := [ Transaction atomicNested: [
					Checkpoint reach: #ranWithoutReservation184.
					owned at: 1 put: #layer.
					#ran ] ]
				on: ResourceExhausted
				do: [ :e | e return: #exhausted ].
			again := Transaction atomicNested: [ #reserved ].
			{ refused. owned at: 1. again } ] ].
	self assert: { #exhausted. #entry. #reserved } equals: outcome.
	self assert: 0 equals: (self arrivalsAt: #ranWithoutReservation184)
]
