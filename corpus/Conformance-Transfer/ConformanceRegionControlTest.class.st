"The control of a region follows its owner (spec §4.17.5, §4.19.2, §11.9.3): the ways in which the new owner of a unit
gets at the unit's region, and that nobody else does.

- F-34.3-571, F-34.3-572: OwnedRegion containing:, for the claimant alone, and while the region is lent.
- F-34.3-573, F-34.3-574: TransferReceiver >> region, where the result is a value, and in every state.
- F-34.3-575: Array >> regionAt: on the answer of parallelCollectTransfer:.
- F-34.3-576: OwnedRegion >> unit."
Class {
	#name : #ConformanceRegionControlTest,
	#superclass : #ConformanceTransferUnitCase,
	#category : 'Conformance-Transfer'
}

{ #category : #support }
ConformanceRegionControlTest >> claimed [
	"A receiver, and the root of the unit that it has claimed."
	| receiver |
	receiver := TransferReceiver new.
	[ TransferResult build: [ Array with: #root with: (Array with: 7) ] ] futureTransferTo: receiver.
	^ { receiver. receiver claim }
]

{ #category : #support }
ConformanceRegionControlTest class >> nameOf: aBlock [
	"The name of the exception that aBlock signals, or #none."
	^ [ aBlock value. #none ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #support }
ConformanceRegionControlTest >> nameOf: aBlock [
	^ self class nameOf: aBlock
]

{ #category : #support }
ConformanceRegionControlTest >> assertControl: aRegion [
	"Every use of the control is open to this process: dissolve the unit, allocate, register, seal again."
	| object footprint unit |
	self assert: (aRegion unit isKindOf: TransferUnit).
	self assert: #RegionSealed equals: (self nameOf: [ aRegion allocateDuring: [ Array new: 1 ] ]).
	aRegion unit unseal.
	self assert: aRegion unit isNil.
	object := aRegion allocateDuring: [ Array with: 5 ].
	self assert: aRegion descriptor == (OwnedRegion containing: object) descriptor.
	footprint := aRegion registerSubregionContaining: { object }.
	self assert: aRegion descriptor == (OwnedRegion containing: object) descriptor description: 'in a registered subregion'.
	aRegion unregister: footprint.
	unit := TransferUnit define: aRegion.
	self assert: unit == aRegion unit
]

{ #category : #support }
ConformanceRegionControlTest >> while: aFootprint isLentDo: aBlock [
	"A structured child holds an exclusive borrow of aFootprint while aBlock runs."
	| gate |
	gate := SharedStorage size: 1 initial: false.
	TaskScope run: [ :scope |
		scope fork: [ [ gate at: 1 ] whileFalse: [ Processor yield ]. 0 ] under: (BorrowRequest exclusive: aFootprint).
		aBlock ensure: [ gate at: 1 put: true ] ]
]

{ #category : #'tests - the query' }
ConformanceRegionControlTest >> testTheClaimantAloneGetsTheRegionOfAResult [
	<conforms: 'F-34.3-571'>
	| root region footprint |
	root := self claimed at: 2.
	region := OwnedRegion containing: root.
	self assert: region descriptor == (OwnedRegion containing: (root at: 2)) descriptor.
	self assertControl: region.
	region unit unseal.
	footprint := region registerRangeOf: root from: 1 length: 1.
	region allocateDuring: [
		TaskScope run: [ :scope |
			| child borrower |
			"What a child allocates here lies in the region, and the region is not the child's."
			child := scope fork: [ ConformanceRegionControlTest nameOf: [ OwnedRegion containing: (Array new: 1) ] ].
			self assert: #child -> #OwnershipError equals: #child -> child value.
			borrower := scope
				fork: [ :authority | ConformanceRegionControlTest nameOf: [ OwnedRegion containing: authority leases first footprint target ] ]
				under: (BorrowRequest exclusive: footprint).
			self assert: #borrower -> #OwnershipError equals: #borrower -> borrower value ] ].
	region unregister: footprint.
	self assert: #accepted equals: (self send: root of: region).
	self assert: #previousOwner -> #OwnershipError equals: #previousOwner -> (self nameOf: [ OwnedRegion containing: root ])
]

{ #category : #'tests - the query' }
ConformanceRegionControlTest >> testEveryUseOfAPreviousOwnersControlIsRefused [
	"§4.17.5, event 1: what the previous owner has kept names the region and authorizes nothing any more."
	| region root control |
	region := OwnedRegion create.
	root := self rootIn: region.
	control := region control.
	self assert: #accepted equals: (self send: root of: region).
	{ [ region unit ].
		[ control unit ].
		[ region registeredFootprints ].
		[ region registerSubregionContaining: { root } ].
		[ region registerRangeOf: root from: 1 length: 1 ].
		[ control wholeRegionFootprint ].
		[ region grants ].
		[ region allocateDuring: [ Array new: 1 ] ].
		[ TransferUnit define: region ] }
			doWithIndex: [ :use :i | self assert: i -> #OwnershipError equals: i -> (self nameOf: use) ]
]

{ #category : #'tests - the query' }
ConformanceRegionControlTest >> testWhatLiesInNoRegionOfMine [
	"§4.17.5: a value, an object that no region was selected for, one of a shared region, and one of another process."
	| shared |
	shared := SharedRegion create.
	{ 3. nil. #symbol. 'text'. #(1 2). (Array new: 1). (shared allocateDuring: [ Array new: 1 ]). Array. (SharedStorage size: 1 initial: nil) }
		doWithIndex: [ :object :i | self assert: i -> #OwnershipError equals: i -> (self nameOf: [ OwnedRegion containing: object ]) ]
]

{ #category : #'tests - the query' }
ConformanceRegionControlTest >> testTheOwnerAsksWhileTheRegionIsLent [
	<conforms: 'F-34.3-572'>
	| region root footprint |
	region := OwnedRegion create.
	root := self rootIn: region.
	footprint := region registerSubregionContaining: { root }.
	self while: footprint isLentDo: [
		self assert: #AccessSuspended equals: (self nameOf: [ root at: 1 ]).
		self assert: region descriptor == (OwnedRegion containing: root) descriptor.
		self assert: region unit isNil ].
	self while: region control wholeRegionFootprint isLentDo: [
		| again |
		again := OwnedRegion containing: root.
		self assert: region descriptor == again descriptor.
		self assert: again unit isNil.
		self assert: #AccessSuspended equals: (self nameOf: [ again allocateDuring: [ Array new: 1 ] ]) ].
	self assert: 1 equals: (region allocateDuring: [ Array new: 1 ]) size
]

{ #category : #'tests - the query' }
ConformanceRegionControlTest >> testTheQueriesInATransaction [
	"§4.17.5: transactional, with no effect to roll back."
	| claimed receiver root results seen |
	claimed := self claimed.
	receiver := claimed at: 1.
	root := claimed at: 2.
	results := #(1 2) parallelCollectTransfer: [ :each | TransferResult build: [ Array with: each ] ].
	seen := Transaction atomic: [
		{ (OwnedRegion containing: root) descriptor regionId.
			receiver region descriptor regionId.
			receiver region unit isSealed.
			(results regionAt: 2) descriptor == (OwnedRegion containing: (results at: 2)) descriptor } ].
	self assert: (seen at: 1) equals: (seen at: 2).
	self assert: (seen at: 3).
	self assert: (seen at: 4)
]

{ #category : #'tests - the receiver' }
ConformanceRegionControlTest >> testAResultThatIsAValue [
	<conforms: 'F-34.3-573'>
	| receiver region |
	receiver := TransferReceiver new.
	[ | own |
		own := OwnedRegion create.
		own allocateDuring: [ Array with: 7 ].
		TransferResult root: 42 unit: (TransferUnit define: own) ] futureTransferTo: receiver.
	self assert: 42 equals: receiver claim.
	self assert: #OwnershipError equals: (self nameOf: [ OwnedRegion containing: 42 ]).
	region := receiver region.
	self assertControl: region.
	self assert: region descriptor == receiver region descriptor
]

{ #category : #'tests - the receiver' }
ConformanceRegionControlTest >> testTheReceiverInEveryState [
	<conforms: 'F-34.3-574'>
	| gate receiver root others elsewhere |
	gate := SharedStorage size: 1 initial: false.
	receiver := TransferReceiver new.
	elsewhere := [ [ ConformanceRegionControlTest nameOf: [ receiver region ] ] future value ].
	[ [ gate at: 1 ] whileFalse: [ Processor yield ]. TransferResult build: [ Array with: #root ] ] futureTransferTo: receiver.
	self assert: #pending -> #TransferStateError equals: receiver state -> (self nameOf: [ receiver region ]).
	self assert: #pending -> #OwnershipError equals: receiver state -> elsewhere value.
	gate at: 1 put: true.
	[ receiver isReady ] whileFalse: [ Processor yield ].
	self assert: #ready -> #TransferStateError equals: receiver state -> (self nameOf: [ receiver region ]).
	root := receiver claim.
	self assert: #claimed -> #OwnershipError equals: receiver state -> elsewhere value.
	TaskScope run: [ :scope |
		self assert: #child -> #OwnershipError equals: #child -> (scope fork: [ ConformanceRegionControlTest nameOf: [ receiver region ] ]) value ].
	2 timesRepeat: [ self assert: receiver region descriptor == (OwnedRegion containing: root) descriptor ].
	self assert: #claimed -> #AlreadyClaimed equals: receiver state -> (self nameOf: [ receiver claim ]).
	self assertControl: receiver region.
	receiver region unit unseal.
	self assert: #accepted equals: (self send: root of: receiver region).
	self assert: #claimed -> #OwnershipError equals: receiver state -> (self nameOf: [ receiver region ]).
	others := {
		#abandoned -> [ :r | [ TransferResult build: [ Array with: 1 ] ] futureTransferTo: r. r abandon ].
		#failed -> [ :r | [ ZeroDivide signal ] futureTransferTo: r. self nameOf: [ r claim ] ] }.
	others do: [ :each |
		| other |
		other := TransferReceiver new.
		each value value: other.
		self assert: each key -> #TransferStateError equals: other state -> (self nameOf: [ other region ]) ]
]

{ #category : #'tests - the receiver' }
ConformanceRegionControlTest >> testALaterTurnOfTheReceivingActor [
	"§4.19.2: the receiving domain is the actor, whichever of its turns has claimed the result."
	| actor |
	actor := self actor.
	self assert: #(#root 1) equals: (actor request: #claimAResult) value.
	self assert: #(#TransferUnit nil 2) equals: (actor request: #dissolveWhatTheReceiverHas) value.
	self assert: #OwnershipError equals: (actor request: #regionAfterHandingItOn: with: self actor) value
]

{ #category : #'tests - a collection of results' }
ConformanceRegionControlTest >> testTheRegionsOfACollectionOfResults [
	<conforms: 'F-34.3-575'>
	| results descriptors |
	results := #(10 20 30) parallelCollectTransfer: [ :each |
		| own |
		own := OwnedRegion create.
		own allocateDuring: [ Array with: each ].
		TransferResult root: each unit: (TransferUnit define: own) ].
	self assert: #(10 20 30) equals: results asLiteralArray.
	descriptors := (1 to: 3) asArray collect: [ :i | (results regionAt: i) descriptor ].
	self assert: 3 equals: (descriptors collect: [ :each | each regionId ]) asSet size.
	results at: 2 put: #other.
	self assert: (descriptors at: 2) == (results regionAt: 2) descriptor.
	{ results copy. (results collect: [ :each | each ]). (results copyFrom: 1 to: 3). results asReadOnlyCopy. (Array new: 3) }
		doWithIndex: [ :other :i | self assert: i -> #OwnershipError equals: i -> (self nameOf: [ other regionAt: 1 ]) ].
	#(0 4 -1) do: [ :index | self assert: index -> #SubscriptOutOfBounds equals: index -> (self nameOf: [ results regionAt: index ]) ].
	self assertControl: (results regionAt: 1).
	self assertControl: (results regionAt: 2)
]

{ #category : #'tests - a collection of results' }
ConformanceRegionControlTest >> testThePositionsAreInTheOrderOfTheResults [
	"§11.9.3: an element that is storage of its unit, and its position, name the same region; until that unit alone has gone on."
	| results region |
	results := (1 to: 40) asArray parallelCollectTransfer: [ :each | TransferResult build: [ Array with: #root with: each ] ].
	RuntimeDiagnostics collectGarbage.
	1 to: 40 do: [ :i | self assert: (results regionAt: i) descriptor == (OwnedRegion containing: (results at: i)) descriptor ].
	region := results regionAt: 7.
	region unit unseal.
	self assert: #accepted equals: (self send: (results at: 7) of: region).
	self assert: #OwnershipError equals: (self nameOf: [ results regionAt: 7 ]).
	self assert: (results regionAt: 8) unit isSealed
]

{ #category : #'tests - a collection of results' }
ConformanceRegionControlTest >> testACollectionOfResultsThatIsLentOrEmpty [
	"§4.17.5: the answer reads nothing of the collection, so no grant over it suspends the answer. §11.9.9: an empty
	answer is the answer of the operation too."
	| home results footprint none |
	home := OwnedRegion create.
	results := home allocateDuring: [ #(1 2) parallelCollectTransfer: [ :each | TransferResult build: [ Array with: each ] ] ].
	footprint := home registerSubregionContaining: { results }.
	self while: footprint isLentDo: [
		self assert: #AccessSuspended equals: (self nameOf: [ results at: 1 ]).
		self assert: (results regionAt: 1) unit isSealed ].
	none := #() parallelCollectTransfer: [ :each | TransferResult build: [ Array with: each ] ].
	self assert: 0 -> #SubscriptOutOfBounds equals: none size -> (self nameOf: [ none regionAt: 1 ])
]

{ #category : #'tests - a collection of results' }
ConformanceRegionControlTest >> testACollectionOfResultsThatGoesOn [
	"§11.9.3: it answers the domain that received the units, as long as this owns them, whoever has the collection. An actor
	that has received the collection, and one of the units besides, is another domain."
	| home results actor region |
	home := OwnedRegion create.
	results := home allocateDuring: [
		#(1 2) parallelCollectTransfer: [ :each | TransferResult root: each unit: (TransferUnit define: OwnedRegion create) ] ].
	actor := self actor.
	region := results regionAt: 1.
	actor send: #receive: with: (TransferArgument root: 1 unit: region unit).
	self assert: #OwnershipError equals: (self nameOf: [ results regionAt: 1 ]).
	self assert: (results regionAt: 2) unit isSealed.
	actor send: #receive: with: (TransferArgument root: results unit: (TransferUnit define: home)).
	self assert: #(#OwnershipError #OwnershipError) equals: (actor request: #namesOfTheRegionsOfMyRoot) value.
	self assert: #OwnershipError equals: (self nameOf: [ results at: 2 ]).
	self assert: (results regionAt: 2) unit isSealed
]

{ #category : #'tests - the unit' }
ConformanceRegionControlTest >> testTheUnitOfARegion [
	<conforms: 'F-34.3-576'>
	| region unit root |
	region := OwnedRegion create.
	self assert: region unit isNil.
	unit := TransferUnit define: region.
	self assert: unit == region unit.
	self assert: #OwnershipError equals: [ ConformanceRegionControlTest nameOf: [ unit unseal ] ] future value.
	unit unseal.
	self assert: region unit isNil.
	root := self claimed at: 2.
	"The unit as it came, still sealed, by the descriptor that its region has."
	self actor send: #receive: with: (TransferArgument root: root unit: (OwnedRegion containing: root) unit).
	self assert: #OwnershipError equals: (self nameOf: [ root at: 1 ])
]
