"Shared regions of ordinary objects (spec §4.5, §4.14.5, §3.3-3.4, §16.6; ADR-019 J; slice
WS-A9.4). J.1: SharedRegion create answers a region of the shared domain its creator manages;
control answers the region's RegionControl to that manager alone, and creation is refused inside a
transaction. J.2: allocateDuring: selects the region for the selecting execution's allocations, a
constructor's included, for any holder of the region — but an exception and a value's
construction storage go to the process's own region, and the children of a structured operation
allocate in their invoker's domain —; no existing object is converted. J.3: every execution reads
and writes the region's objects through their methods, reflection and the bulk primitives, each
slot one shared access. J.4: a store is validated for repeated sharing before the slot changes.
J.5: a compound update is atomic only inside Transaction atomic:. J.6: the manager registers
subregions and ranges and lends them through a structured operation's plan; while the borrow
lives the lent objects are the holder's, and TransferUnit define: and basicResize: refuse the
region and its objects. J.7: allocations into the region inside a transaction are tentative, and
lending inside one goes through a collection's plan, which grants transaction-locally (ADR-020
H.2). J.8 — an image save refusing a live shared region — is the
manytalk CLI's test. The rows are Conformance-SharedAccess's (F-34.3-224 to F-34.3-228); these
cover the rest of J. Children and futures report through SharedStorage cells and the class-side
faultOf:, never through the test case, which is process-owned and crosses no boundary."
Class {
	#name : #SharedRegionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #probing }
SharedRegionTest class >> endOf: aBlock [
	"What aBlock answers; or, where a parallel collection in it fails, the class name of the first callback's failure and
	its text."
	^ aBlock
		on: CollectionFailure
		do: [ :e | e return: e failures first className -> e failures first messageText ]
]

{ #category : #probing }
SharedRegionTest class >> faultOf: aBlock [
	"#ok after aBlock completed, or the class name of the authority, boundary or transaction error
	it signalled as a Symbol. Class-side, so that a child calls it without capturing the test case."
	^ [ aBlock value. #ok ]
		on: OwnershipError, BoundaryViolation, TransactionEffectError, InvalidArgument
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #fixtures }
SharedRegionTest >> faultOf: aBlock [
	^ self class faultOf: aBlock
]

{ #category : #'tests - creation' }
SharedRegionTest >> testCreateAnswersARegionItsCreatorManages [
	"J.1: a fresh, empty shared region, answered as its boundary-shareable capability; its
	management capability, a RegionControl, is the creator's; a shared region is never sealed."
	| shared |
	shared := SharedRegion create.
	self assert: (shared isKindOf: SharedRegion).
	self assert: (shared control isKindOf: RegionControl).
	self assert: shared control == shared control.
	self deny: shared isSealed.
	self assert: 'a SharedRegion' equals: shared printString.
	self assert: shared registeredFootprints isEmpty.
	self assert: shared grants isEmpty.
	self assert: (shared descriptor isKindOf: RegionDescriptor).
	self should: [ SharedRegion new ] raise: Error.
	self deny: SharedRegion create == shared
]

{ #category : #'tests - creation' }
SharedRegionTest >> testControlIsTheManagersOnly [
	"J.1, J.6: control answers the RegionControl to the managing principal only; a future holding
	the region gets OwnershipError — and still allocates into the region and writes its objects."
	| shared object |
	shared := SharedRegion create.
	object := shared allocateDuring: [ Array with: 0 ].
	self assert: #OwnershipError equals: [ SharedRegionTest faultOf: [ shared control ] ] future value.
	self assert: #OwnershipError equals: [ SharedRegionTest faultOf: [ shared grants ] ] future value.
	self assert: #ok equals: [ SharedRegionTest faultOf: [
		object at: 1 put: (shared allocateDuring: [ Array with: #future ]) ] ] future value.
	self assert: #future equals: ((object at: 1) at: 1)
]

{ #category : #'tests - creation' }
SharedRegionTest >> testCreationIsRefusedInsideATransaction [
	"J.1, J.7 (§4.14.5 'Transactions'; H.2): SharedRegion create is a forbidden effect inside
	Transaction atomic:, refused before any effect."
	| fault |
	fault := Transaction atomic: [ SharedRegionTest faultOf: [ SharedRegion create ] ].
	self assert: #TransactionEffectError equals: fault
]

{ #category : #'tests - allocation' }
SharedRegionTest >> testAllocationBySelectionCoversTheExecutionsAllocations [
	"J.2 (§4.12.2, §4.14.5 'Allocation'): while the region is selected every allocation of the
	execution belongs to it — a store of a process-owned object into such an object is refused —,
	AllocationDomain current answers the region, and the previous domain comes back on every
	exit, a nested owned region's included."
	| shared owned made inner |
	shared := SharedRegion create.
	owned := OwnedRegion create.
	made := shared allocateDuring: [
		self assert: AllocationDomain current == shared.
		Array with: 1 with: 2 ].
	inner := shared allocateDuring: [
		| nested |
		nested := owned allocateDuring: [
			self assert: AllocationDomain current == owned control.
			Array new: 1 ].
		self assert: AllocationDomain current == shared.
		nested ].
	self assert: AllocationDomain current isNil.
	self assert: #BoundaryViolation equals: (self faultOf: [ made at: 1 put: inner ]).
	self assert: #BoundaryViolation equals: (self faultOf: [ made at: 1 put: (Array new: 1) ]).
	self assert: 1 equals: (made at: 1).
	self assert: #ok equals: (self faultOf: [ made at: 1 put: (shared allocateDuring: [ Array new: 1 ]) ])
]

{ #category : #'tests - allocation' }
SharedRegionTest >> testExistingObjectsAreNeverConverted [
	"J.2 (§4.5): selecting the region converts nothing; an object allocated before stays where
	it was — still the process's, so storing it into the region's object is refused."
	| before shared made |
	before := Array with: #before.
	shared := SharedRegion create.
	made := shared allocateDuring: [ before at: 1 put: #still. Array new: 1 ].
	self assert: #BoundaryViolation equals: (self faultOf: [ made at: 1 put: before ]).
	self assert: #still equals: (before at: 1).
	self assert: made first isNil
]

{ #category : #'tests - allocation' }
SharedRegionTest >> testExceptionsAndValuesLeaveTheSelection [
	"J.2: an exception allocated while the region is selected signals and is handled as anywhere
	— its Context could never be stored into a shared object —, and a value constructed there is
	completed and storable into the region's objects (§4.14.5: values leave the region)."
	| shared made value |
	shared := SharedRegion create.
	made := shared allocateDuring: [ Array new: 1 ].
	self assert: 7 equals: (shared allocateDuring: [
		[ Error signal: 'inside the selection' ] on: Error do: [ :e | e return: 7 ] ]).
	value := shared allocateDuring: [ ReferenceFreeLinkFixture payload: 3 next: nil ].
	self assert: value isCompleted.
	made at: 1 put: value.
	self assert: 3 equals: (made at: 1) payload
]

{ #category : #'tests - allocation' }
SharedRegionTest >> testChildrenAllocateInTheirInvokersDomain [
	"J.2 (§4.3: a child's default lease is established in a region of the invoker's ownership
	domain or a lease it holds): the children of a structured operation forked while the region is
	selected allocate in their invoker's own domain, not in the region — what they answer is the
	invoker's after their settlement, so storing it into the region's object is refused."
	| shared made answered |
	shared := SharedRegion create.
	made := shared allocateDuring: [ Array new: 1 ].
	answered := shared allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope fork: [ Array with: #fromChild ].
			scope join.
			child value ] ].
	self assert: #fromChild equals: (answered at: 1).
	self assert: #BoundaryViolation equals: (self faultOf: [ made at: 1 put: answered ])
]

{ #category : #'tests - access' }
SharedRegionTest >> testEveryExecutionReadsAndWritesTheRegionsObjects [
	"J.3 (§4.14.5 'Access'): any holder of a reference reads and writes the slots — through
	methods, reflection and the indexed primitives —, a String's bytes too; each a shared access."
	| shared slots bytes builder |
	shared := SharedRegion create.
	slots := shared allocateDuring: [ Array new: 3 ].
	bytes := shared allocateDuring: [ ByteBuffer new: 3 ].
	builder := shared allocateDuring: [ StringBuilder new ].
	[ slots at: 1 put: #future. slots basicAt: 2 put: 42. builder instVarAt: 3 put: 7. bytes at: 1 put: 97 ] future value.
	self assert: #future equals: (slots at: 1).
	self assert: 42 equals: (slots basicAt: 2).
	self assert: 7 equals: (builder instVarAt: 3).
	self assert: 7 equals: builder size.
	builder instVarAt: 3 put: 0.
	slots basicAt: 3 put: #main.
	self assert: #main equals: ([ slots at: 3 ] future value).
	bytes at: 2 put: 98; at: 3 put: 99.
	self assert: 98 equals: ([ bytes at: 2 ] future value).
	self assert: 'abc' equals: bytes asString.
	self assert: 3 equals: bytes asByteArray size.
	self assert: 99 equals: (bytes asByteArray at: 3)
]

{ #category : #'tests - access' }
SharedRegionTest >> testBulkPrimitivesReadTheRegionsObjectsSlotBySlot [
	"J.3 (the audit of resolve_object's callers): shallowCopy, asReadOnlyCopy and the string
	builder read and write a region's object slot by slot through the access mode, inside a
	transaction as outside."
	| shared slots copy frozen builder long |
	shared := SharedRegion create.
	slots := shared allocateDuring: [ Array with: 1 with: #two with: 'three' ].
	copy := slots shallowCopy.
	self assert: slots equals: copy.
	copy at: 1 put: (Array new: 1).
	self assert: 1 equals: (slots at: 1).
	frozen := slots asReadOnlyCopy.
	self assert: #two equals: (frozen at: 2).
	self assert: #(1 #two) asArray equals: (Transaction atomic: [
		slots at: 1 put: 1. Array with: (slots at: 1) with: (slots shallowCopy at: 2) ]).
	"The string builder: its counts and its buffer are the region's, written through the mode; a
	buffer it outgrows is replaced by one allocated in the selected domain, so it grows inside the
	selection, and outside it a replacement that is not the region's is refused."
	builder := shared allocateDuring: [ StringBuilder new ].
	builder nextPutAll: 'shared '.
	shared allocateDuring: [ builder nextPutAll: 'region' ].
	self assert: 'shared region' equals: builder contents.
	long := 'xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx'.
	self assert: #BoundaryViolation equals: (self faultOf: [ builder nextPutAll: long ]).
	self assert: 'shared region' equals: builder contents.
	shared allocateDuring: [ builder nextPutAll: long ].
	self assert: 53 equals: builder size.
	self assert: 'shared region' , long equals: (Transaction atomic: [ builder contents ])
]

{ #category : #'tests - access' }
SharedRegionTest >> testStoresAreValidatedForRepeatedSharing [
	"J.4 (§4.14.5 'Stored references', §7.5): a store of an ordinary block, a Context or a
	process-owned object is BoundaryViolation before the slot changes, inside a transaction as
	outside; values, SharedReferences, Symbols and the region's own objects are stored."
	| shared slots reference |
	shared := SharedRegion create.
	slots := shared allocateDuring: [ Array new: 2 ].
	reference := SharedStorage size: 1 initial: 0.
	self assert: #BoundaryViolation equals: (self faultOf: [ slots at: 1 put: [ :x | x ] ]).
	self assert: #BoundaryViolation equals: (self faultOf: [ slots at: 1 put: thisContext ]).
	self assert: #BoundaryViolation equals: (self faultOf: [ slots at: 1 put: OrderedCollection new ]).
	self assert: slots first isNil.
	self assert: #BoundaryViolation equals: (Transaction atomic: [ self class faultOf: [ slots at: 1 put: Set new ] ]).
	self assert: slots first isNil.
	slots at: 1 put: reference; at: 2 put: (shared allocateDuring: [ Array new: 1 ]).
	self assert: slots first == reference.
	slots at: 1 put: #symbol; at: 2 put: 3 / 4.
	self assert: (3 / 4) equals: (slots at: 2)
]

{ #category : #'tests - transactions' }
SharedRegionTest >> testACompoundUpdateIsAtomicOnlyInsideATransaction [
	"J.5, J.7 (§3.3, §16.3): a transaction's writes to two region objects publish at its commit;
	an abort publishes none; an object the transaction allocated into the region is tentative — a
	commit publishes it with the writes, an abort takes it away."
	| shared first second holder |
	shared := SharedRegion create.
	first := shared allocateDuring: [ Array with: 0 ].
	second := shared allocateDuring: [ Array with: 0 ].
	holder := shared allocateDuring: [ Array new: 1 ].
	Transaction atomic: [
		first at: 1 put: 1.
		second at: 1 put: 1.
		holder at: 1 put: (shared allocateDuring: [ Array with: #committed ]) ].
	self assert: #(1 1) asArray equals: (Array with: (first at: 1) with: (second at: 1)).
	self assert: #committed equals: ((holder at: 1) at: 1).
	[ Transaction atomic: [
		first at: 1 put: 2.
		second at: 1 put: 2.
		holder at: 1 put: (shared allocateDuring: [ Array with: #discarded ]).
		Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ].
	self assert: #(1 1) asArray equals: (Array with: (first at: 1) with: (second at: 1)).
	self assert: #committed equals: ((holder at: 1) at: 1)
]

{ #category : #'tests - management' }
SharedRegionTest >> testTheManagerLendsASubregionExclusively [
	"J.6 (§4.14.5 'Management', §4.15.4-4.15.6): the manager registers a subregion and lends it
	exclusively to a child; while the child holds, the child reads and writes its objects, every
	other execution's access — the manager's, a future's — is AccessSuspended, the region's other
	objects stay open, and the manager's grants list the borrow; after the return everyone
	accesses the objects again."
	| shared lent open log footprint |
	shared := SharedRegion create.
	lent := shared allocateDuring: [ Array with: 0 ].
	open := shared allocateDuring: [ Array with: 0 ].
	log := SharedStorage size: 4 initial: 0.
	footprint := shared registerSubregionContaining: { lent }.
	self assert: footprint isValid.
	self assert: 1 equals: shared registeredFootprints size.
	TaskScope run: [ :scope |
		scope
			fork: [
				lent at: 1 put: #child.
				log at: 1 put: (lent at: 1).
				[ (log at: 2) = 0 ] whileTrue: [ Processor yield ].
				#held ]
			under: (BorrowRequest exclusive: footprint).
		[ (log at: 1) = 0 ] whileTrue: [ Processor yield ].
		self assert: #AccessSuspended equals: (self faultOf: [ lent at: 1 ]).
		self assert: #AccessSuspended equals: (self faultOf: [ lent at: 1 put: #manager ]).
		self assert: #AccessSuspended equals: [ SharedRegionTest faultOf: [ lent at: 1 put: #future ] ] future value.
		open at: 1 put: #stillOpen.
		self assert: 1 equals: shared grants size.
		self assert: #exclusive equals: (shared grants first at: 1).
		self assert: #subregion equals: (shared grants first at: 2).
		log at: 2 put: 1.
		scope join ].
	self assert: #child equals: (log at: 1).
	self assert: #child equals: (lent at: 1).
	lent at: 1 put: #manager.
	self assert: #manager equals: [ lent at: 1 ] future value.
	self assert: #stillOpen equals: (open at: 1).
	self assert: shared grants isEmpty
]

{ #category : #'tests - management' }
SharedRegionTest >> testARangeIsRegisteredAndLentReadOnly [
	"J.6: the manager registers a range of one of the region's objects and lends it read-only to a
	child; reads proceed everywhere, writes of the range are suspended for every execution — the
	child's own included —, the object's other slots stay writable."
	| shared object footprint log |
	shared := SharedRegion create.
	object := shared allocateDuring: [ Array with: 0 with: 0 with: 0 with: 0 ].
	footprint := shared control registerRangeOf: object from: 1 length: 2.
	log := SharedStorage size: 4 initial: 0.
	TaskScope run: [ :scope |
		scope
			fork: [
				log at: 1 put: (object at: 1).
				log at: 2 put: (SharedRegionTest faultOf: [ object at: 2 put: #child ]).
				log at: 3 put: 1.
				[ (log at: 4) = 0 ] whileTrue: [ Processor yield ].
				#read ]
			under: (BorrowRequest readOnly: footprint).
		[ (log at: 3) = 0 ] whileTrue: [ Processor yield ].
		self assert: #AccessSuspended equals: (self faultOf: [ object at: 1 put: #manager ]).
		self assert: #AccessSuspended equals: [ SharedRegionTest faultOf: [ object at: 2 put: #future ] ] future value.
		self assert: 0 equals: (object at: 2).
		object at: 4 put: #outsideTheRange.
		log at: 4 put: 1.
		scope join ].
	self assert: 0 equals: (log at: 1).
	self assert: #AccessSuspended equals: (log at: 2).
	self assert: #outsideTheRange equals: (object at: 4).
	object at: 1 put: #afterTheReturn.
	self assert: #afterTheReturn equals: (object at: 1)
]

{ #category : #'tests - management' }
SharedRegionTest >> testTheRegionNeverBecomesATransferUnitOrOwnedStorage [
	"J.6 (§4.14.5: the region and its objects cannot become a transfer unit or owned storage):
	TransferUnit define: refuses a shared region with OwnershipError, its manager included, and a
	region object's basicResize: — a structural change of owned storage — is refused too."
	| shared object |
	shared := SharedRegion create.
	object := shared allocateDuring: [ Array new: 4 ].
	self assert: #OwnershipError equals: (self faultOf: [ TransferUnit define: shared ]).
	self assert: #OwnershipError equals: (self faultOf: [ object basicResize: 2 ]).
	self assert: 4 equals: object size
]

{ #category : #'tests - transactions' }
SharedRegionTest >> testLendingInsideATransactionGrantsTransactionLocally [
	"J.7 (§4.16.5; ADR-019 H.2; ADR-020 H.2, I.3, I.6, I.7, R.3; slice WS-A10.2): lending a shared
	region inside a transaction is transaction-compatible borrowing, through a collection's plan
	only: the manager registers a range of the region's object outside the transaction and lends
	it exclusively to the one member of a parallelCollect: inside it — a transaction-local grant,
	installed in the round that advances the shared epoch —, which writes and reads the slot; the
	outer commit publishes the write, and the grant has returned by then. The whole-region
	footprint's creation and a task scope stay refused inside the transaction before effect."
	| shared object footprint answers |
	shared := SharedRegion create.
	object := shared allocateDuring: [ Array with: 1 with: 2 ].
	footprint := shared control registerRangeOf: object from: 1 length: 1.
	answers := Transaction atomic: [
		{ (#(1) parallelCollect: [ :i |
				object at: 1 put: 41.
				(object at: 1) + i ]
				under: (BorrowRequest exclusiveEach: { footprint })) first.
		  SharedRegionTest faultOf: [ shared control wholeRegionFootprint ].
		  SharedRegionTest faultOf: [ TaskScope run: [ :scope | scope join ] ] } ].
	self assert: #(42 #TransactionEffectError #TransactionEffectError) asArray equals: answers.
	self assert: 41 equals: (object at: 1).
	self assert: 2 equals: (object at: 2)
]

{ #category : #'tests - result collections' }
SharedRegionTest >> testAResultCollectionInTheRegionHoldsNothingOwned [
	"§4.21.2, §11.6: under a selected shared region the result collection of parallelCollect: is an object of the region, so
	each element has to be admissible for repeated sharing, as for a store: outside a transaction and inside one. Up to
	0.11.0 the runtime put owned elements into it, which every process could then reach. The text says what to do instead."
	| shared owned |
	shared := SharedRegion create.
	owned := 'the result collection lies in a shared region, and this element belongs to a process or an actor: let the callback allocate it in the shared region, with allocateDuring:, or collect outside the region'.
	#(#array #inAValue #fromItsOwnRegion) do: [ :kind |
		| run |
		run := [ shared allocateDuring: [ #(1 2) parallelCollect: [ :i | SharedRegionTest ownedElement: kind ] ] ].
		self assert: #BoundaryViolation -> owned equals: (SharedRegionTest endOf: run).
		self assert: #BoundaryViolation equals: (Transaction atomic: [ (SharedRegionTest endOf: run) key ]) ].
	self assert: #BoundaryViolation
		equals: (SharedRegionTest endOf: [ shared allocateDuring: [ #(1) parallelCollect: [ :i | [ i ] ] ] ]) key
]

{ #category : #probing }
SharedRegionTest class >> ownedElement: aSymbol [
	"What a callback may not put into a result collection of a shared region: an Array of its default storage, as it is or
	in a value, and one in a region of its own."
	aSymbol == #array ifTrue: [ ^ Array with: 1 ].
	aSymbol == #inAValue ifTrue: [ ^ 1 -> (Array with: 1) ].
	^ Transaction restrictsEffects
		ifTrue: [ Array with: 1 ]
		ifFalse: [ OwnedRegion create allocateDuring: [ Array with: 1 ] ]
]

{ #category : #'tests - result collections' }
SharedRegionTest >> testAResultCollectionInTheRegionHoldsNoBorrowedObject [
	"The element is the invoker's own, which the callback has borrowed. A future runs it all."
	| shared ended |
	shared := SharedRegion create.
	ended := [
		| region mine |
		region := OwnedRegion create.
		mine := region allocateDuring: [ Array with: 1 ].
		(SharedRegionTest endOf: [ shared allocateDuring: [
			#(1) parallelCollect: [ :i | mine ] under: (BorrowRequest readOnly: region control wholeRegionFootprint) ] ]) key ] future value.
	self assert: #BoundaryViolation equals: ended
]

{ #category : #'tests - result collections' }
SharedRegionTest >> testAResultCollectionInTheRegionHoldsWhatMayBeShared [
	"Values, objects that the callbacks allocate in the region, and shared and protocol objects; outside a transaction and
	inside one. Another process reads the elements. A collection whose results lie elsewhere holds owned elements as before."
	| shared run |
	shared := SharedRegion create.
	run := [ shared allocateDuring: [
		#(1 2 3 4) parallelCollect: [ :i |
			i = 1 ifTrue: [ 'one' ] ifFalse: [
				i = 2 ifTrue: [ shared allocateDuring: [ Array with: #two ] ] ifFalse: [
					i = 3 ifTrue: [ Array ] ifFalse: [ shared ] ] ] ] ] ].
	{ run value. Transaction atomic: run } do: [ :results |
		self assert: 'one' equals: (results at: 1).
		self assert: #two equals: [ (results at: 2) at: 1 ] future value.
		self assert: Array equals: (results at: 3).
		self assert: shared == (results at: 4) ].
	self assert: #(1 2) asArray equals: ((#(1 2) parallelCollect: [ :i | Array with: i ]) collect: [ :each | each at: 1 ]) asArray.
	self assert: 2 equals: (OwnedRegion create allocateDuring: [ #(1 2) parallelCollect: [ :i | Array with: i ] ]) size
]
