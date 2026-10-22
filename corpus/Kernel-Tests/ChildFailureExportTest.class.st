"Failure across closed-child boundaries (spec §19.4, §19.5, §19.9, §20.4, §20.14, §27.6.4; ADR-020
F.2, F.5, G.4, R.4; slice WS-X2.1): where a child's failure lands once its child aborted. 'After a
child abort, the identity objects of its reconstruction belong to the parent transaction' (§19.9),
so each test hands such an object to the enclosing transaction, which then aborts carrying it as
the #survivingReference of a ChildFailureCarrierFixture: the outer boundary refuses it — it is
discarded with the transaction — and delivers a descriptive TransactionFailure with the field
omitted. An object placed outside the transaction would cross typed instead.

A family member's FailureDescription, encoded under the member's report label and relabelled into
the parent's label when its failure is established; an atomicNested: layer's description, encoded
into the enclosing label's chunks once the layer's own label is detached; and a layer's reserved
TransactionFailure, allocated in the enclosing label's chunks at the layer's entry and delivered
under exhaustion. The reservation's leg injects a fault and skips without the cargo feature
fault-injection. The Rust side (crates/mt-interp/tests/transactions.rs, crates/mt-tx/tests/
hooks.rs) checks the chunk labels themselves and that an export which retries leaves the
reservation unarmed."
Class {
	#name : #ChildFailureExportTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ChildFailureExportTest >> skipWithoutFaultInjection [
	"Skip the test in an image whose runtime has no fault hook (the governor answers
	#notAvailable): a production build."
	(RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: 1 during: [ nil ]) == #notAvailable
		ifTrue: [ self skip: 'needs feature fault-injection' ]
]

{ #category : #fixture }
ChildFailureExportTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began: a note the aborted
	transaction makes survives its rollback (ADR-019 P)."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #fixture }
ChildFailureExportTest >> abortCarrying: aBlock [
	"Run a transaction that evaluates aBlock — whose value is an object the transaction obtained
	from a closed child's failure — and then aborts with a ChildFailureCarrierFixture carrying that
	object as its #survivingReference: answer what the handler outside received."
	^ [ Transaction atomic: [
			(ChildFailureCarrierFixture new reference: aBlock value) signal: 'the transaction fails with it' ] ]
		on: TransactionFailure, ChildFailureCarrierFixture
		do: [ :e | e return: e ]
]

{ #category : #fixture }
ChildFailureExportTest >> assertRefusedByTheOuterBoundary: aFailure [
	"The outer boundary refused the carried object as a reference into the aborted transaction's
	chunks (§19.5): a descriptive TransactionFailure tagged with the carrier, the field omitted."
	self assert: (aFailure isKindOf: TransactionFailure).
	self assert: aFailure isDescriptive.
	self assert: #ChildFailureCarrierFixture equals: aFailure tag.
	self assert: aFailure description isOmitted
]

{ #category : #'tests - members' }
ChildFailureExportTest >> testAMembersDescriptionBelongsToTheParentAfterItsEstablishment [
	"ADR-020 F.2 (§19.9, §20.4): a member of a transaction-compatible parallelCollect: fails; its
	failure, encoded under its report label, is established and its report label relabelled into
	the parent's label, so the CollectionFailure the parent handles holds a description of the
	parent transaction — readable there, its message text the member's — which the parent's abort
	then refuses as a surviving reference: the description goes with the transaction."
	| failure |
	failure := self abortCarrying: [
		| description |
		description := [ #(1 2) parallelCollect: [ :i | i = 2 ifTrue: [ Error signal: 'the member fails' ]. i ].
			nil ]
			on: CollectionFailure
			do: [ :aggregate | aggregate return: (aggregate failures at: 1) ].
		Checkpoint reach: ('member: ' , description messageText) asSymbol.
		description ].
	self assertRefusedByTheOuterBoundary: failure.
	self assert: 1 equals: (self arrivalsAt: #'member: the member fails')
]

{ #category : #'tests - members' }
ChildFailureExportTest >> testAMembersDescriptionIsCommittedWithTheParent [
	"ADR-020 F.2: the description relabelled into the parent's label becomes committed state with
	the parent's commit: after the transaction and a collection it is whole."
	| description |
	description := Transaction atomic: [
		[ #(1 2 3) parallelCollect: [ :i | i = 3 ifTrue: [ Error signal: 'the third fails' ]. i ].
		  nil ]
			on: CollectionFailure
			do: [ :aggregate | aggregate return: (aggregate failures at: 1) ] ].
	RuntimeDiagnostics collectGarbage.
	self assert: 'the third fails' equals: description messageText
]

{ #category : #'tests - layers' }
ChildFailureExportTest >> testALayersDescriptionBelongsToTheEnclosingTransaction [
	"ADR-020 F.2, G.4 (§19.9, §20.14): an atomicNested: layer fails with an exception that has no
	escape schema; its description, encoded in the enclosing label's chunks, and the descriptive
	TransactionFailure carrying it, built there after the layer's discard, are the enclosing
	transaction's: its abort refuses the description as a surviving reference."
	| failure |
	failure := self abortCarrying: [
		| delivered |
		delivered := [ Transaction atomicNested: [ TransactionSchemalessErrorFixture new signal: 'the layer fails' ] ]
			on: TransactionFailure
			do: [ :e | e return: e ].
		Checkpoint reach: ('layer: ' , delivered tag , ' ' , delivered isDescriptive printString) asSymbol.
		delivered description ].
	self assertRefusedByTheOuterBoundary: failure.
	self assert: 1 equals: (self arrivalsAt: #'layer: TransactionSchemalessErrorFixture true')
]

{ #category : #'tests - layers' }
ChildFailureExportTest >> testALayersReservationBelongsToTheEnclosingTransaction [
	"ADR-020 F.5 (§27.6.4, §19.9; the fault (#duringFailureEncoding, #reporting,
	#failureEncode)): a layer's encoding cannot allocate, so its boundary delivers the layer's
	reserved TransactionFailure, which its entry allocated in the enclosing label's chunks and
	which is armed only now — the Error's tag and origin, #encodingExhaustion —; the enclosing
	transaction's abort then refuses it as a surviving reference."
	| fired var failure |
	self skipWithoutFaultInjection.
	fired := RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: 1 during: [
		failure := self abortCarrying: [
			| delivered |
			delivered := [ Transaction atomicNested: [ Error signal: 'the layer is exhausted' ] ]
				on: TransactionFailure
				do: [ :e | e return: e ].
			Checkpoint reach: ('reservation: ' , delivered reason , ' ' , delivered tag , ' ' , delivered origin , ' ' , delivered description isNil printString) asSymbol.
			delivered ] ].
	self assert: fired.
	self assert: 1 equals: (self arrivalsAt: #'reservation: encodingExhaustion Error error true').
	self assertRefusedByTheOuterBoundary: failure
]
