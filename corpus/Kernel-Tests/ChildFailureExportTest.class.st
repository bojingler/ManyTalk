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
under exhaustion. What the failed operation retained of its own children goes with it, as the
causes of the description (§19.11.9, §27.6.6), at a member's, a layer's and the outer boundary, and so does
what an operation retained whose failure is a cause of the one that leaves: the
descriptions of the discarded children are made again outside the discarded chunks, within one
payload's limits, and a reference in one is judged for the new recipient. So is the description that a
TransactionFailure carries, which crosses any number of boundaries as itself (ADR-019 L.6). The legs
that inject a fault skip without the cargo feature fault-injection. The Rust side (crates/mt-interp/tests/transactions.rs, crates/mt-tx/tests/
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

{ #category : #fixture }
ChildFailureExportTest class >> failingAt: aLevel with: aValue [
	"A collection of two in a collection of two, aLevel deep. The second callback of the innermost one
	fails with aValue, and its failure leaves them all."
	^ #(1 2) parallelCollect: [ :i |
		i = 1 ifTrue: [ i ] ifFalse: [
			aLevel = 1
				ifTrue: [ (TransactionValueFailureFixture new setPayload: aValue; yourself) signal: 'the innermost fails' ]
				ifFalse: [ self failingAt: aLevel - 1 with: aValue ] ] ]
]

{ #category : #fixture }
ChildFailureExportTest class >> sharingLevels: aNumber [
	"A value of aNumber levels, each of which pairs the level below with itself."
	^ (1 to: aNumber) inject: 'leaf' into: [ :below :each | below -> below ]
]

{ #category : #fixture }
ChildFailureExportTest >> assert: aDescription leadsThrough: aNumber to: aValue [
	"aDescription is a collection's, with aNumber - 1 further ones below it, each the only cause of the
	one above, and then the fixture's with aValue; none is cut."
	| var description |
	description := aDescription.
	aNumber timesRepeat: [
		self assert: #CollectionFailure equals: description className.
		self deny: description isTruncated.
		self assert: 1 equals: description causes size.
		description := description causes first ].
	self assert: #TransactionValueFailureFixture equals: description className.
	self assert: 'the innermost fails' equals: description messageText.
	self assert: description isTyped.
	self assert: (description fieldAt: #payload ifAbsent: [ nil ]) == aValue.
	self assert: description causes isEmpty
]

{ #category : #'tests - nested failures' }
ChildFailureExportTest >> testEachBoundaryKeepsTheFailuresBelow [
	"§19.11.9, §20.4: three collections deep in a transaction. The innermost failure crosses two
	members' boundaries before the handler, a layer's or the transaction's own after them. A
	collection of the storage afterwards finds nothing of the discarded chunks."
	| value handled layered failure |
	value := ChildFailureExportTest sharingLevels: 20.
	handled := Transaction atomic: [
		[ ChildFailureExportTest failingAt: 3 with: (ChildFailureExportTest sharingLevels: 20). nil ]
			on: CollectionFailure
			do: [ :aggregate | aggregate return: aggregate failures first ] ].
	layered := Transaction atomic: [
		[ Transaction atomicNested: [ ChildFailureExportTest failingAt: 3 with: (ChildFailureExportTest sharingLevels: 20) ]. nil ]
			on: TransactionFailure
			do: [ :e | e return: e description ] ].
	failure := [ Transaction atomic: [ ChildFailureExportTest failingAt: 3 with: (ChildFailureExportTest sharingLevels: 20) ]. nil ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	RuntimeDiagnostics collectGarbage.
	self assert: handled leadsThrough: 2 to: value.
	self assert: layered leadsThrough: 3 to: value.
	self assert: #CollectionFailure equals: failure tag.
	self assert: failure description leadsThrough: 3 to: value
]

{ #category : #fixture }
ChildFailureExportTest class >> run: aBlock inChildren: anInteger [
	"Evaluate aBlock in so many closed children, each in the one before."
	^ anInteger = 0
		ifTrue: [ aBlock value ]
		ifFalse: [ Transaction atomicNested: [ self run: aBlock inChildren: anInteger - 1 ] ]
]

{ #category : #fixture }
ChildFailureExportTest >> failureOf: aBlock [
	"The TransactionFailure that the handler outside receives when a transaction evaluates aBlock."
	^ [ Transaction atomic: aBlock. nil ] on: TransactionFailure do: [ :e | e return: e ]
]

{ #category : #fixture }
ChildFailureExportTest class >> partsOf: aFailure [
	"What a TransactionFailure tells of the exception that crossed first."
	| description |
	description := aFailure description.
	^ {
		aFailure tag.
		aFailure messageText.
		aFailure reason.
		aFailure origin.
		description className.
		description messageText.
		description isTyped.
		description isOmitted.
		description isTruncated }
]

{ #category : #fixture }
ChildFailureExportTest class >> forward: aNotification [
	"Signal aNotification and forward it."
	^ [ aNotification signal: 'forwarded' ] on: Notification do: [ :e | e pass ]
]

{ #category : #'tests - several boundaries' }
ChildFailureExportTest >> testATransactionFailureCrossesLaterBoundariesAsItself [
	"§19.8, §19.9; ADR-019 L.6: what a child's boundary delivers belongs to the enclosing transaction.
	When that is discarded as well, the handler outside is told of the exception that crossed first, in
	the same words. A collection afterwards finds nothing of the discarded storage."
	{ [ TransactionSchemalessErrorFixture signal: 'described' ].
		[ ChildFailureExportTest forward: TransactionSchemalessNotificationFixture new ] } do: [ :fail |
		| first |
		first := self failureOf: fail.
		self assert: 'described' equals: (self failureOf: [ TransactionSchemalessErrorFixture signal: 'described' ]) description messageText.
		1 to: 3 do: [ :children | | failure |
			failure := self failureOf: [ ChildFailureExportTest run: fail inChildren: children ].
			RuntimeDiagnostics collectGarbage.
			self
				assert: (ChildFailureExportTest partsOf: first)
				equals: (ChildFailureExportTest partsOf: failure) ] ]
]

{ #category : #fixture }
ChildFailureExportTest >> toldOf: anException in: aRegion writing: someNames [
	"What the handler outside is told of anException, which leaves a transaction while aRegion, where it lies,
	is lent exclusively. The borrower has written into its variables someNames by then. A child has made it:
	so its signal puts no Context of mine there, with which the region could not be lent."
	^ [ [ anException signal ] on: Error do: [ :first |
		TaskScope run: [ :scope |
			scope
				fork: [
					someNames do: [ :each | anException instVarNamed: each put: #theBorrowers ].
					Checkpoint reach: #written.
					Checkpoint await: #told ]
				under: (BorrowRequest exclusive: aRegion control wholeRegionFootprint).
			Checkpoint await: #written.
			self should: [ anException messageText ] raise: AccessSuspended.
			Transaction atomic: [ first pass ] ] ] ]
		on: Error
		do: [ :failure |
			Checkpoint reach: #told.
			failure return: { failure class name } , (ChildFailureExportTest partsOf: failure) ]
]

{ #category : #'tests - several boundaries' }
ChildFailureExportTest >> testATransactionFailureThatIsLentIsToldOfByItsClass [
	"§19.11.5, §4.15.4: a failure that the process may not read when it leaves a further transaction is told
	of by its class alone, and not by the exception that crossed first, which its slots name. What its borrower
	has written there stays with the borrower."
	| region lent |
	region := OwnedRegion create.
	lent := (region allocateDuring: [ #(1) parallelCollect: [ :each |
		ChildFailureExportTest new failureOf: [ ChildFailureExportTest forward: TransactionSchemalessNotificationFixture new ] ] ]) first.
	self assert: { #TransactionSchemalessNotificationFixture. #nonError } equals: { lent tag. lent origin }.
	self
		assert: { #TransactionFailure. #TransactionFailure. #TransactionFailure. #descriptive. #error. #TransactionFailure. nil. false. true. true }
		equals: (self toldOf: lent in: region writing: #(#messageText #tag #origin)).
	self assert: { #theBorrowers. #theBorrowers } equals: { lent tag. lent origin }
]

{ #category : #'tests - several boundaries' }
ChildFailureExportTest >> testAnErrorThatIsLentIsToldOfByItsClass [
	"§19.11.5, §4.15.4: the same for an Error of a program, whose schema delivers it as itself where the process may
	read it."
	| region lent |
	region := OwnedRegion create.
	lent := (region allocateDuring: [ #(1) parallelCollect: [ :each |
		(ProjectionPairFailureFixture first: 1 second: 2) messageText: 'mine'; yourself ] ]) first.
	self
		assert: { #TransactionFailure. #ProjectionPairFailureFixture. #ProjectionPairFailureFixture. #descriptive. #error. #ProjectionPairFailureFixture. nil. false. true. true }
		equals: (self toldOf: lent in: region writing: #(#messageText #first)).
	self assert: #theBorrowers equals: lent messageText
]

{ #category : #'tests - several boundaries' }
ChildFailureExportTest >> testAForwardedNotificationWithoutASchemaEndsTheProcess [
	"§18.2, §19.8; ADR-019 L.6: with no handler outside the transaction the delivered failure ends the process,
	whether a child lay between or not. Up to 0.10.0 atomic: answered nil."
	0 to: 2 do: [ :children | | outcome |
		outcome := [ Transaction atomic: [
			ChildFailureExportTest
				run: [ ChildFailureExportTest forward: TransactionSchemalessNotificationFixture new ]
				inChildren: children.
			5 ] ] future awaitOutcome.
		self assert: #TransactionFailure equals: outcome failureDescription className ]
]

{ #category : #'tests - several boundaries' }
ChildFailureExportTest >> testTheFailuresBelowCrossEveryBoundary [
	"§19.11.9, §20.4: a collection's failure has no schema, so a child's boundary delivers it described.
	The descriptions below it go on with that one."
	| value |
	value := ChildFailureExportTest sharingLevels: 20.
	0 to: 2 do: [ :children | | failure |
		failure := self failureOf: [
			ChildFailureExportTest
				run: [ ChildFailureExportTest failingAt: 2 with: (ChildFailureExportTest sharingLevels: 20) ]
				inChildren: children ].
		RuntimeDiagnostics collectGarbage.
		self assert: #CollectionFailure equals: failure tag.
		self assert: failure description leadsThrough: 2 to: value ]
]

{ #category : #'tests - several boundaries' }
ChildFailureExportTest >> testAReferenceIsJudgedAtEachBoundary [
	"§19.4, §19.5: a description is judged again with what it holds. An object from before the transaction
	stays through every boundary. One of the enclosing transaction stays when the child is discarded and
	not when the transaction is; the description says that it is missing."
	| before |
	before := Array with: #before.
	#(#before #inside) do: [ :which | | after |
		after := self failureOf: [ | carried |
			carried := which == #before ifTrue: [ before ] ifFalse: [ Array with: #inside ].
			[ Transaction atomicNested: [
				(TransactionRegionZeroFailure new setNote: 3 reference: carried; yourself) signal: 'carries' ] ]
				on: TransactionFailure
				do: [ :e |
					(e description fieldAt: #reference ifAbsent: [ #missing ]) == carried
						ifTrue: [ Checkpoint reach: #keptInTheTransaction ].
					e pass ] ].
		self assert: #TransactionRegionZeroFailure equals: after tag.
		self assert: 'carries' equals: after description messageText.
		self assert: after description isOmitted.
		self assert: (after description fieldAt: #reference ifAbsent: [ #missing ])
			== (which == #before ifTrue: [ before ] ifFalse: [ #missing ]) ].
	self assert: 2 equals: (self arrivalsAt: #keptInTheTransaction)
]

{ #category : #'tests - several boundaries' }
ChildFailureExportTest >> testAFailureCrossesAProcessBetweenTwoTransactions [
	"§9.5, §20.4: the failure of a future whose transaction failed is a TransactionFailure in its observer
	too, and goes on through the observer's own transaction. A member of a collection fails in a child of
	its own: the failure among the causes of the collection's keeps the description it carries."
	| expected observed again collected cause |
	expected := ChildFailureExportTest partsOf: (self failureOf: [ TransactionSchemalessErrorFixture signal: 'described' ]).
	observed := [ [ Transaction atomic: [
			ChildFailureExportTest run: [ TransactionSchemalessErrorFixture signal: 'described' ] inChildren: 1 ] ] future value.
		nil ] on: TransactionFailure do: [ :e | e return: e ].
	self assert: expected equals: (ChildFailureExportTest partsOf: observed).
	again := self failureOf: [ ChildFailureExportTest run: [ observed signal ] inChildren: 1 ].
	collected := self failureOf: [
		Transaction atomicNested: [
			#(1) parallelCollect: [ :i |
				Transaction atomicNested: [ TransactionSchemalessErrorFixture signal: 'described' ] ] ] ].
	RuntimeDiagnostics collectGarbage.
	self assert: expected equals: (ChildFailureExportTest partsOf: again).
	self assert: #CollectionFailure equals: collected tag.
	cause := collected description causes first.
	self assert: #TransactionFailure equals: cause className.
	self assert: cause isTyped.
	self assert: expected equals: (ChildFailureExportTest partsOf: cause reconstruct)
]

{ #category : #'tests - several boundaries' }
ChildFailureExportTest >> testAnIndependentFailureKeepsTheDescriptionItCarries [
	"§9.5, §19.8: the runtime's other delivery of a failure that it does not reconstruct. The description
	was made in the transaction; the one that arrives is not that object, and says the same."
	| failure |
	failure := [ Transaction atomic: [ | description |
			description := FailureDescription of: (TransactionSchemalessErrorFixture new messageText: 'described'; yourself).
			(IndependentFailure on: description) signal ].
		nil ] on: Error do: [ :e | e return: e ].
	self assert: IndependentFailure equals: failure class.
	self assert: #TransactionSchemalessErrorFixture equals: failure tag.
	self assert: 'described' equals: failure failureDescription messageText
]

{ #category : #'tests - several boundaries' }
ChildFailureExportTest >> testDescriptionsWithinDescriptionsEndAtALimit [
	"§19.11.9: a program can put a description into the failure that the next one describes, as often as it
	likes. The export follows sixteen. The last one that it makes, and no other, says that it is not whole;
	where sixteen are all there are, none does."
	#(16 17 99) do: [ :nestings | | failure var description var levels |
		failure := [ Transaction atomic: [
				((1 to: nestings) inject: (Error new messageText: 'the innermost'; yourself) into: [ :inner :each |
					IndependentFailure on: (FailureDescription of: inner) ]) signal ].
			nil ] on: Error do: [ :e | e return: e ].
		self assert: IndependentFailure equals: failure class.
		description := failure failureDescription.
		levels := 1.
		[ (description fieldAt: #failureDescription ifAbsent: [ nil ]) isNil ] whileFalse: [
			"The text of an outer one names the inner ones and is cut itself where there are many."
			nestings < 99 ifTrue: [ self deny: description isTruncated ].
			description := description fieldAt: #failureDescription ifAbsent: [ nil ].
			levels := levels + 1 ].
		self assert: { nestings. 16 } equals: { nestings. levels }.
		self assert: { nestings. nestings > 16 } equals: { nestings. description isOmitted }.
		self assert: { nestings. nestings > 16 } equals: { nestings. description isTruncated }.
		nestings = 16 ifTrue: [ self assert: 'the innermost' equals: description messageText ] ]
]

{ #category : #'tests - several boundaries' }
ChildFailureExportTest >> testAnExhaustedLaterBoundaryNamesTheFirstFailure [
	"§27.6.4; ADR-019 L.7: whichever allocation for the reporting fails at whichever boundary, what
	arrives has the tag and the origin of the exception that crossed first."
	self skipWithoutFaultInjection.
	{ TransactionSchemalessErrorFixture -> #error. TransactionSchemalessNotificationFixture -> #nonError } do: [ :expected |
		| var nth var fired reasons |
		reasons := OrderedCollection new.
		nth := 0.
		fired := true.
		[ fired ] whileTrue: [
			nth := nth + 1.
			fired := RuntimeFaultInjection
				failAt: #duringFailureEncoding
				class: #reporting
				operation: #failureEncode
				nth: nth
				during: [ | failure |
					failure := self failureOf: [
						ChildFailureExportTest
							run: [ [ expected key signal ] on: expected key do: [ :e | e pass ] ]
							inChildren: 1 ].
					self assert: { nth. expected key name. expected value } equals: { nth. failure tag. failure origin }.
					reasons add: failure reason ] ].
		self assert: (reasons includes: #encodingExhaustion) description: reasons printString.
		self assert: #descriptive equals: reasons last.
		self assert: reasons size > 5 description: reasons printString ]
]

{ #category : #fixture }
ChildFailureExportTest class >> aggregateOf: descriptions omitting: aNumber [
	"A collection's failure that retains descriptions, as if so many callbacks had failed, and counts
	aNumber more. Which callbacks fail before the first failure cancels the others is a matter of the
	schedule."
	^ CollectionFailure new
		instVarNamed: 'failures' put: descriptions asArray;
		instVarNamed: 'omitted' put: aNumber;
		yourself
]

{ #category : #fixture }
ChildFailureExportTest class >> descriptionOfAMemberFailingWith: aValue [
	^ [ #(1) parallelCollect: [ :i | (TransactionValueFailureFixture new setPayload: aValue; yourself) signal ] ]
		on: CollectionFailure
		do: [ :aggregate | aggregate return: aggregate failures first ]
]

{ #category : #'tests - nested failures' }
ChildFailureExportTest >> testTheFailuresBelowShareOneLimit [
	"§19.8, §1.4: the descriptions made again are one payload. Equal values in two of them count once;
	of two that differ and do not fit together the first is kept, and the second description says that
	its value is missing."
	| fail equal different |
	fail := [ :leaves |
		[ Transaction atomic: [
			(ChildFailureExportTest
				aggregateOf: (leaves collect: [ :leaf | ChildFailureExportTest descriptionOfAMemberFailingWith: ((1 to: 20000) inject: leaf into: [ :below :each | each -> below ]) ])
				omitting: 0) signal ].
		  nil ] on: TransactionFailure do: [ :e | e return: e description ] ].
	equal := fail value: #(a a).
	self assert: 2 equals: equal causes size.
	equal causes do: [ :each |
		self deny: each isTruncated.
		self assert: 20000 equals: (each fieldAt: #payload ifAbsent: [ nil ]) key ].
	different := fail value: #(a b).
	self assert: 2 equals: different causes size.
	self assert: 20000 equals: (different causes first fieldAt: #payload ifAbsent: [ nil ]) key.
	self deny: different causes first isTruncated.
	self assert: different causes last isTruncated.
	self assert: different causes last isOmitted.
	self deny: different causes last isTyped.
	self assert: #missing equals: (different causes last fieldAt: #payload ifAbsent: [ #missing ])
]

{ #category : #'tests - nested failures' }
ChildFailureExportTest >> testAnAggregateThatLeavesFailuresOutSaysSo [
	"§27.6.6: a structured operation retains sixteen failures and counts the others. Its description
	does not claim that its causes are all, in a process's outcome as after a transaction."
	#(0 1) do: [ :omitted |
		| outcome failure |
		outcome := [
			(ChildFailureExportTest aggregateOf: { FailureDescription of: (Error new messageText: 'retained'; yourself) } omitting: omitted) signal ] future awaitOutcome.
		failure := [ Transaction atomic: [
				(ChildFailureExportTest aggregateOf: { ChildFailureExportTest descriptionOfAMemberFailingWith: 7 } omitting: omitted) signal ].
			nil ] on: TransactionFailure do: [ :e | e return: e ].
		{ outcome failureDescription. failure description } do: [ :description |
			self assert: 1 equals: description causes size.
			self assert: omitted > 0 equals: description isTruncated ] ]
]

{ #category : #'tests - nested failures' }
ChildFailureExportTest >> testAReferenceBelowIsJudgedForTheRecipient [
	"§19.4, §9.4: the description of a transaction's failure may keep a reference to an object of the
	process that ran it. The outcome of that process, which others read, leaves it out and says so."
	| outcome cause |
	outcome := [
		| owned kept |
		owned := Array with: #owned.
		"A note that is no text makes the delivery descriptive; the reference stays."
		kept := [ Transaction atomic: [ (TransactionRegionZeroFailure new setNote: 3 reference: owned; yourself) signal: 'carries' ] ]
			on: TransactionFailure
			do: [ :e | e return: e description ].
		(kept fieldAt: #reference ifAbsent: [ nil ]) == owned
			ifTrue: [ (ChildFailureExportTest aggregateOf: { kept } omitting: 0) signal ]
			ifFalse: [ #notKept ] ] future awaitOutcome.
	self assert: outcome isFailed.
	self assert: #CollectionFailure equals: outcome failureDescription className.
	cause := outcome failureDescription causes first.
	self assert: #TransactionRegionZeroFailure equals: cause className.
	self assert: 'carries' equals: cause messageText.
	self assert: cause isOmitted.
	self assert: #missing equals: (cause fieldAt: #reference ifAbsent: [ #missing ])
]

{ #category : #fixture }
ChildFailureExportTest class >> described: aNumber as: aString [
	"So many descriptions of a failure, told apart by their texts."
	^ (1 to: aNumber) collect: [ :each | FailureDescription of: (Error new messageText: aString , each printString; yourself) ]
]

{ #category : #fixture }
ChildFailureExportTest class >> chainOf: someNumbers failingItselfAt: aLevel [
	"The failure of a collection that retains as many descriptions as the first of someNumbers says, caused by one that
	retains as many as the second says, and so on. The one at aLevel, if there is one, has a failure of the operation
	itself besides."
	| var failure |
	failure := nil.
	someNumbers size to: 1 by: -1 do: [ :level | | next |
		next := self aggregateOf: (self described: (someNumbers at: level) as: level printString , '.') omitting: 0.
		level = aLevel ifTrue: [ next instVarNamed: 'operationFailures' put: (self described: 1 as: 'the operation') asArray ].
		failure isNil ifFalse: [ next cause: failure ].
		failure := next ].
	^ failure
]

{ #category : #fixture }
ChildFailureExportTest >> linksOfChain: someNumbers failingItselfAt: aLevel [
	"The descriptions of such a chain, link by link, in the outcome of a process that fails with it, after a transaction
	that it leaves, and after a closed child and its transaction."
	^ {
		[ (ChildFailureExportTest chainOf: someNumbers failingItselfAt: aLevel) signal ] future awaitOutcome failureDescription.
		(self failureOf: [ (ChildFailureExportTest chainOf: someNumbers failingItselfAt: aLevel) signal ]) description.
		(self failureOf: [
			ChildFailureExportTest
				run: [ (ChildFailureExportTest chainOf: someNumbers failingItselfAt: aLevel) signal ]
				inChildren: 1 ]) description }
		collect: [ :each | { each } , (each causes copyFrom: 1 to: someNumbers size - 1) ]
]

{ #category : #fixture }
ChildFailureExportTest class >> tellOf: aDescription [
	"Signal an exception caused by the failure of a collection that retains aDescription."
	^ (TransactionSchemalessErrorFixture new
		cause: (self aggregateOf: { aDescription } omitting: 0);
		yourself) signal: 'told'
]

{ #category : #'tests - causes' }
ChildFailureExportTest >> testACauseKeepsTheFailuresOfItsChildren [
	"§19.11.9: a collection fails in the body of a scope, or a handler tells of its failure with one of its own. What
	failed in the collection is in the description of its failure, and that is a cause of the other. Up to 0.11.0 that
	description had no causes and did not say that any were missing."
	| value scoped |
	value := ChildFailureExportTest sharingLevels: 20.
	scoped := [ TaskScope run: [ :scope |
		ChildFailureExportTest failingAt: 2 with: (ChildFailureExportTest sharingLevels: 20) ] ] future awaitOutcome failureDescription.
	self assert: #ScopeFailure equals: scoped className.
	self deny: scoped isTruncated.
	self assert: 1 equals: scoped causes size.
	self assert: scoped causes first leadsThrough: 2 to: value.
	0 to: 2 do: [ :children | | failure |
		failure := self failureOf: [
			ChildFailureExportTest
				run: [
					[ ChildFailureExportTest failingAt: 2 with: (ChildFailureExportTest sharingLevels: 20) ]
						on: CollectionFailure
						do: [ :e | (TransactionSchemalessErrorFixture new cause: e; yourself) signal: 'told' ] ]
				inChildren: children ].
		RuntimeDiagnostics collectGarbage.
		self assert: #TransactionSchemalessErrorFixture equals: failure tag.
		self deny: failure description isTruncated.
		self assert: 1 equals: failure description causes size.
		self assert: failure description causes first leadsThrough: 2 to: value ]
]

{ #category : #'tests - causes' }
ChildFailureExportTest >> testTheFailuresOfACausesChildrenShareOneBound [
	"§27.6.6: a description has as many entries of children as one operation retains, sixteen, however many of the
	failures in its chain have some: first the exception's own, then those of its causes, the nearest first. A
	description whose entries are left out says so, and no other does."
	{ #(10 6) -> #(10 6).
		#(10 7 0 2) -> #(10 6 0 0).
		#(16 1) -> #(16 0).
		#(0 16 1) -> #(0 16 0) } do: [ :each |
		(self linksOfChain: each key failingItselfAt: 0) do: [ :links |
			links doWithIndex: [ :link :level | | wanted kept |
				wanted := each key at: level.
				kept := each value at: level.
				self assert: #CollectionFailure equals: link className.
				self
					assert: ((1 to: kept) collect: [ :i | level printString , '.' , i printString ]) asArray
					equals: ((level = 1 ifTrue: [ link causes allButFirst: links size - 1 ] ifFalse: [ link causes ])
						collect: [ :child | child messageText ]) asArray.
				self assert: { each key. level. kept < wanted } equals: { each key. level. link isTruncated } ] ] ]
]

{ #category : #'tests - causes' }
ChildFailureExportTest >> testTheFailuresOfACausesChildrenShareOnePayload [
	"§19.8: what is made again for the children of the exception and for those of its cause is one payload. Of two values that
	do not fit together the exception's child keeps its own, and the description of the cause's child says that one is
	missing. Equal ones count once."
	#(#(a a) #(a b)) do: [ :leaves | | description own causes fits |
		description := (self failureOf: [ | failures |
			failures := leaves collect: [ :leaf |
				ChildFailureExportTest
					aggregateOf: { ChildFailureExportTest descriptionOfAMemberFailingWith: ((1 to: 20000) inject: leaf into: [ :below :each | each -> below ]) }
					omitting: 0 ].
			(failures at: 1) cause: (failures at: 2); signal ]) description.
		self assert: 2 equals: description causes size.
		own := description causes last.
		causes := description causes first causes first.
		fits := leaves first = leaves last.
		self assert: 20000 equals: (own fieldAt: #payload ifAbsent: [ nil ]) key.
		self deny: own isTruncated.
		self assert: { leaves. fits } equals: { leaves. causes isTyped }.
		self assert: { leaves. fits } equals: { leaves. causes isTruncated not }.
		self assert: { leaves. fits } equals: { leaves. (causes fieldAt: #payload ifAbsent: [ nil ]) notNil } ]
]

{ #category : #'tests - causes' }
ChildFailureExportTest >> testAReferenceBelowACauseIsJudgedForTheRecipient [
	"§19.4, §19.11.10: what a child of the cause has described is judged like what a child of the exception has. The
	outcome of a process leaves out a reference to the process's own object. At the end of a transaction one to an object of the
	transaction goes, also when a closed child ends before it, and one to an older object stays."
	| before outcome lost |
	outcome := [ | owned kept |
		owned := Array with: #owned.
		kept := [ Transaction atomic: [ (TransactionRegionZeroFailure new setNote: 3 reference: owned; yourself) signal: 'carries' ] ]
			on: TransactionFailure
			do: [ :e | e return: e description ].
		(kept fieldAt: #reference ifAbsent: [ nil ]) == owned ifTrue: [ ChildFailureExportTest tellOf: kept ] ifFalse: [ #notKept ] ] future awaitOutcome.
	self assert: outcome isFailed.
	lost := outcome failureDescription causes first causes first.
	self assert: 'carries' equals: lost messageText.
	self assert: lost isOmitted.
	self assert: #missing equals: (lost fieldAt: #reference ifAbsent: [ #missing ]).
	before := Array with: #before.
	0 to: 1 do: [ :children |
		#(#before #inside) do: [ :which | | failure cause |
			failure := self failureOf: [ | carried |
				carried := which == #before ifTrue: [ before ] ifFalse: [ Array with: #inside ].
				[ Transaction atomicNested: [
					(TransactionRegionZeroFailure new setNote: 3 reference: carried; yourself) signal: 'carries' ] ]
					on: TransactionFailure
					do: [ :e |
						(e description fieldAt: #reference ifAbsent: [ #missing ]) == carried
							ifTrue: [ Checkpoint reach: #keptInTheTransaction ].
						ChildFailureExportTest run: [ ChildFailureExportTest tellOf: e description ] inChildren: children ] ].
			RuntimeDiagnostics collectGarbage.
			cause := failure description causes first causes first.
			self assert: 'carries' equals: cause messageText.
			self assert: cause isOmitted.
			self assert: (cause fieldAt: #reference ifAbsent: [ #missing ])
				== (which == #before ifTrue: [ before ] ifFalse: [ #missing ]) ] ].
	self assert: 4 equals: (self arrivalsAt: #keptInTheTransaction)
]

{ #category : #'tests - causes' }
ChildFailureExportTest >> testAFailureOfTheOperationItselfIsNoCause [
	"§10.5, §27.6.6: a failure of the operation itself is none of a child's, and the description of the operation's
	failure doesn't have it among its causes. It says that something is missing, as a cause too."
	0 to: 2 do: [ :failing |
		(self linksOfChain: #(1 1) failingItselfAt: failing) do: [ :links |
			self assert: 2 equals: links first causes size.
			self assert: 1 equals: links last causes size.
			self
				assert: { failing. failing = 1. failing = 2 }
				equals: { failing. links first isTruncated. links last isTruncated } ] ]
]

{ #category : #'tests - causes' }
ChildFailureExportTest >> testADescriptionThatTakesNoChildrenSaysSo [
	"§19.11.9: FailureDescription of: describes the exception and its causes alone. Where one of them retains
	failures of children, its description says that they are missing."
	#(#(0 0) #(1 0) #(0 1)) do: [ :numbers | | description |
		description := FailureDescription of: (ChildFailureExportTest chainOf: numbers failingItselfAt: 0).
		self assert: 1 equals: description causes size.
		self assert: description causes first causes isEmpty.
		self
			assert: { numbers. (numbers at: 1) > 0. (numbers at: 2) > 0 }
			equals: { numbers. description isTruncated. description causes first isTruncated } ]
]

{ #category : #'tests - causes' }
ChildFailureExportTest >> testAnExhaustedDescriptionOfACausesChildrenIsMinimal [
	"§27.6.4: wherever memory for the reporting runs out while the children of a cause are described, the minimal
	record is delivered, with the tag of the exception, and nothing half made."
	| fail reasons outcomes |
	self skipWithoutFaultInjection.
	fail := [
		[ #(1) parallelCollect: [ :i | (TransactionValueFailureFixture new setPayload: 'inside' -> i; yourself) signal: 'below' ] ]
			on: CollectionFailure
			do: [ :e | (TransactionSchemalessErrorFixture new cause: e; yourself) signal: 'told' ] ].
	reasons := OrderedCollection new.
	outcomes := OrderedCollection new.
	{ [ :nth |
			| failure |
			failure := [ Transaction atomic: [
					[ fail value ] on: TransactionSchemalessErrorFixture do: [ :e |
						Checkpoint reach: #described.
						e pass ] ] ]
				on: TransactionFailure
				do: [ :e | e return: e ].
			self assert: { nth. #TransactionSchemalessErrorFixture } equals: { nth. failure tag }.
			reasons add: failure reason.
			failure description ].
		[ :nth |
			| outcome |
			outcome := fail future awaitOutcome.
			self assert: outcome isFailed.
			outcomes add: outcome failureDescription isMinimal.
			outcome failureDescription ] } do: [ :run |
		| var nth var fired |
		nth := 0.
		fired := true.
		[ fired ] whileTrue: [
			nth := nth + 1.
			fired := RuntimeFaultInjection
				failAt: #duringFailureEncoding
				class: #reporting
				operation: #failureEncode
				nth: nth
				during: [ | description |
					description := run value: nth.
					"The fault in the child's own description leaves the child a minimal one."
					(description isNil or: [ description isMinimal ]) ifFalse: [ | below |
						below := description causes first.
						self assert: { nth. #CollectionFailure } equals: { nth. below className }.
						self assert: 1 equals: below causes size.
						self
							assert: { nth. true }
							equals: { nth. below causes first isMinimal or: [ below causes first messageText = 'below' ] } ] ] ].
		self assert: nth > 8 description: nth printString ].
	self assert: (reasons includes: #encodingExhaustion) description: reasons printString.
	self assert: #descriptive equals: reasons last.
	self assert: (outcomes includes: true).
	self deny: outcomes last
]
