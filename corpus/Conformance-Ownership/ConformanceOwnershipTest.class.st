"Conformance tests for the stage-1 slice of the ownership protocol (spec §4.12–4.13): region
creation (§4.12.1), the allocation domain and its restoration on normal return, exception and
non-local return (§4.12.2), all-or-none batch registration of ranges (§4.13.3, F-34.3-015) and
the invalidation of range descriptors by a structural mutation of the containing object
(§4.13.4, F-34.3-016; the mutation is Object>>basicResize:), and empty footprints, which overlap
nothing (§4.13.4), so that a union may name one again and again. Membership of an object in a region
is observed through registration: registering a range of a non-member fails with
InvalidFootprint. The registrations a region currently holds are observed with
registeredFootprints, an owner-only inspection."
Class {
	#name : #ConformanceOwnershipTest,
	#superclass : #TestCase,
	#category : 'Conformance-Ownership'
}

{ #category : #tests }
ConformanceOwnershipTest >> testRegionCreationEstablishesDescriptorAndControl [
	| region member stranger |
	region := OwnedRegion create.
	self assert: region descriptor notNil.
	self assert: region control notNil.
	self assert: region control descriptor == region descriptor.
	self deny: region isSealed.
	self assert: region registeredFootprints isEmpty.
	self deny: region descriptor == OwnedRegion create descriptor.
	"An object allocated inside allocateDuring: is a member of the region: a range of a member
	can be registered, a range of a non-member cannot (§4.12.3, §4.13.3)."
	member := region allocateDuring: [ Array new: 3 ].
	stranger := Array new: 3.
	self shouldnt: [ region registerRangeOf: member from: 1 length: 1 ] raise: InvalidFootprint.
	self should: [ region registerRangeOf: stranger from: 1 length: 1 ] raise: InvalidFootprint.
	self assert: region registeredFootprints size = 1
]

{ #category : #tests }
ConformanceOwnershipTest >> testDisjointRangesAllOrNone [
	<conforms: 'F-34.3-015'>
	| region buffer footprints |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 10 ].
	"One specification out of bounds: nothing is registered (§4.13.3)."
	self should: [ region registerDisjointRanges: { { buffer. 1. 3 }. { buffer. 5. 2 }. { buffer. 9. 5 } } ] raise: InvalidFootprint.
	self assert: region registeredFootprints isEmpty.
	"Two specifications that overlap: nothing is registered."
	self should: [ region registerDisjointRanges: { { buffer. 1. 4 }. { buffer. 4. 2 } } ] raise: InvalidFootprint.
	self assert: region registeredFootprints isEmpty.
	"One specification naming an object that is not a member of the region."
	self should: [ region registerDisjointRanges: { { buffer. 1. 2 }. { Array new: 4. 1. 2 } } ] raise: InvalidFootprint.
	self assert: region registeredFootprints isEmpty.
	"A valid batch establishes every registration, in the order of the specifications."
	footprints := region registerDisjointRanges: { { buffer. 1. 3 }. { buffer. 5. 2 }. { buffer. 8. 0 } }.
	self assert: footprints size = 3.
	self assert: (footprints allSatisfy: [ :each | each isRange and: [ each isValid ] ]).
	self assert: (footprints allSatisfy: [ :each | each target == buffer ]).
	self assert: (footprints collect: [ :each | each first ]) = #(1 5 8) asArray.
	self assert: (footprints collect: [ :each | each length ]) = #(3 2 0) asArray.
	self assert: region registeredFootprints size = 3.
	self assert: (footprints allSatisfy: [ :each | region registeredFootprints includes: each ])
]

{ #category : #tests }
ConformanceOwnershipTest >> testStaleRangeDescriptorAfterStructuralMutation [
	<conforms: 'F-34.3-016'>
	| region buffer head tail hashBefore fresh |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 10 ].
	buffer at: 1 put: #first; at: 10 put: #last.
	hashBefore := buffer identityHash.
	head := region registerRangeOf: buffer from: 1 length: 3.
	tail := region registerRangeOf: buffer from: 6 length: 4.
	self assert: head isValid.
	self assert: tail isValid.
	"Shrinking the object is a structural mutation that cannot preserve a range reaching
	beyond the new size: that registration is invalidated atomically (§4.13.4) and the stale
	descriptor fails wherever it is used."
	buffer basicResize: 5.
	self deny: tail isValid.
	self deny: (region registeredFootprints includes: tail).
	self should: [ region unregister: tail ] raise: InvalidFootprint.
	fresh := region registerRangeOf: buffer from: 4 length: 2.
	self should: [ FootprintDescriptor unionOf: { fresh. tail } ] raise: InvalidFootprint.
	"A range within the surviving slots is either preserved or invalidated atomically; a
	descriptor is never half valid."
	head isValid
		ifTrue: [
			self assert: (region registeredFootprints includes: head).
			region unregister: head.
			self deny: head isValid ]
		ifFalse: [
			self deny: (region registeredFootprints includes: head).
			self should: [ region unregister: head ] raise: InvalidFootprint ].
	self should: [ region unregister: head ] raise: InvalidFootprint.
	"The mutation itself is ordinary: identity, the surviving contents and the membership are
	unchanged, the dropped slots are gone."
	self assert: buffer size = 5.
	self assert: buffer identityHash = hashBefore.
	self assert: (buffer at: 1) == #first.
	self should: [ buffer at: 10 ] raise: SubscriptOutOfBounds.
	self assert: fresh isValid.
	self assert: (region registeredFootprints includes: fresh).
	"Read-only storage has no structural mutation."
	self should: [ #(1 2 3) basicResize: 2 ] raise: ImmutableError
]

{ #category : #tests }
ConformanceOwnershipTest >> testAnEmptyFootprintOverlapsNothing [
	"§4.13.4 'Empty footprints': a zero-length range is registered within a registered range, and a
	range around a registered empty one, alone or in a batch; a union takes an empty range, or a
	subregion without a member, beside the footprint that contains its position. A range that holds a
	slot overlaps as before."
	| region buffer outer inner hollow batch |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 10 ].
	outer := region registerRangeOf: buffer from: 1 length: 4.
	inner := region registerRangeOf: buffer from: 3 length: 0.
	region registerRangeOf: buffer from: 7 length: 0.
	region registerRangeOf: buffer from: 6 length: 3.
	self should: [ region registerRangeOf: buffer from: 3 length: 1 ] raise: InvalidFootprint.
	self should: [ region registerRangeOf: buffer from: 7 length: 1 ] raise: InvalidFootprint.
	batch := region registerDisjointRanges: { { buffer. 9. 2 }. { buffer. 10. 0 } }.
	self assert: #(2 0) asArray equals: (batch collect: [ :each | each length ]) asArray.
	hollow := region registerSubregionContaining: #().
	self assert: (FootprintDescriptor unionOf: { outer. inner. hollow }) isValid.
	self
		should: [ FootprintDescriptor unionOf: { outer. inner. outer } ]
		raise: InvalidFootprint
]

{ #category : #tests }
ConformanceOwnershipTest >> testAllocationDomainRestoredOnException [
	| region outer var allocated |
	region := OwnedRegion create.
	outer := AllocationDomain current.
	allocated := nil.
	[ region allocateDuring: [
		allocated := Array new: 2.
		self assert: AllocationDomain current == region control.
		Error signal: 'raised inside the allocation domain' ] ]
		on: Error
		do: [ :exception |
			"The handler runs above the signal point, before the unwinding restores the
			binding (§5.1, §4.12.2)."
			self assert: AllocationDomain current == region control.
			exception return: nil ].
	self assert: AllocationDomain current == outer.
	"Restoring the domain undoes neither the allocation nor ordinary mutations (§4.12.2): the
	object stays a usable member of the region."
	self assert: allocated size = 2.
	allocated at: 1 put: #kept.
	self assert: (allocated at: 1) == #kept.
	self shouldnt: [ region registerRangeOf: allocated from: 1 length: 1 ] raise: InvalidFootprint
]

{ #category : #tests }
ConformanceOwnershipTest >> testAllocationDomainRestoredOnNonLocalReturn [
	| region outer |
	region := OwnedRegion create.
	outer := AllocationDomain current.
	self assert: (self allocateIn: region thenReturn: #escaped) == #escaped.
	self assert: AllocationDomain current == outer
]

{ #category : #tests }
ConformanceOwnershipTest >> testAllocationDomainRestoredOnNormalReturnAndNesting [
	| outerRegion innerRegion outer |
	outerRegion := OwnedRegion create.
	innerRegion := OwnedRegion create.
	outer := AllocationDomain current.
	self assert: (outerRegion allocateDuring: [
		self assert: AllocationDomain current == outerRegion control.
		innerRegion allocateDuring: [ self assert: AllocationDomain current == innerRegion control ].
		self assert: AllocationDomain current == outerRegion control.
		#done ]) == #done.
	self assert: AllocationDomain current == outer.
	self deny: outerRegion control == innerRegion control.
	self deny: outerRegion descriptor == innerRegion descriptor
]

{ #category : #fixtures }
ConformanceOwnershipTest >> allocateIn: aRegion thenReturn: anObject [
	"Leave the allocation domain through a non-local return."
	aRegion allocateDuring: [ ^ anObject ].
	^ #notReached
]

{ #category : #tests }
ConformanceOwnershipTest >> testWhatADescriptorIsMadeOfDoesNotChange [
	"§4.13.1, §4.11.2; ADR-018's amendment on the parts of a descriptor. parts answers a fresh Array each
	time, a union's as a subregion's: what a program stores into it, the union itself included, is not
	in the descriptor, which is formed into other unions and lent as before."
	| region buffer range union |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 4 ].
	range := region registerRangeOf: buffer from: 1 length: 2.
	union := FootprintDescriptor unionOf: { range }.
	#(union subregion) do: [ :kind |
		| descriptor part |
		part := kind == #union ifTrue: [ range ] ifFalse: [ region allocateDuring: [ Array new: 1 ] ].
		descriptor := kind == #union ifTrue: [ union ] ifFalse: [ region registerSubregionContaining: { part } ].
		self assert: (descriptor parts at: 1) == part.
		descriptor parts at: 1 put: descriptor.
		self assert: 1 equals: descriptor parts size.
		self assert: (descriptor parts at: 1) == part.
		self assert: (SharedRegion create allocateDuring: [ descriptor parts at: 1 ]) == part ].
	self assert: (FootprintDescriptor unionOf: { union }) isValid.
	TaskScope run: [ :scope |
		scope fork: [ buffer at: 1 put: #lent ] under: (BorrowRequest exclusive: union).
		scope join ].
	self assert: #lent equals: (buffer at: 1)
]

{ #category : #tests }
ConformanceOwnershipTest >> testAUnionIsWhatItsRecordSays [
	"§4.13.1, §28.2: a program that reaches the Array in a union by reflection and stores something else
	into it has a union that describes nothing. It is formed into no other union and lent to nobody:
	InvalidFootprint, whether the thing is no footprint, the union itself, which has no end, or a
	footprint that its owner could not lend."
	| region elsewhere storage |
	region := OwnedRegion create.
	elsewhere := [ OwnedRegion create control wholeRegionFootprint ] future value.
	storage := [ (SharedStorage managedSize: 1 initial: 0) footprint ] future value.
	#(immediate nothing itself elsewhere storage) do: [ :kind |
		| union thing lent |
		union := FootprintDescriptor unionOf: {
			region registerRangeOf: (region allocateDuring: [ Array new: 1 ]) from: 1 length: 1 }.
		thing := kind == #immediate
			ifTrue: [ 7 ]
			ifFalse: [ kind == #itself
				ifTrue: [ union ]
				ifFalse: [ kind == #elsewhere ifTrue: [ elsewhere ] ifFalse: [ kind == #storage ifTrue: [ storage ] ifFalse: [ nil ] ] ] ].
		(union instVarAt: 6) at: 1 put: thing.
		self assert: (union parts at: 1) == thing.
		self should: [ FootprintDescriptor unionOf: { union } ] raise: InvalidFootprint.
		lent := TaskScope run: [ :scope |
			[ scope fork: [ 0 ] under: (BorrowRequest exclusive: union). #lent ]
				on: InvalidFootprint
				do: [ :e | e return: #InvalidFootprint ] ].
		self assert: #InvalidFootprint equals: lent ]
]

{ #category : #tests }
ConformanceOwnershipTest >> testFootprintsCollectedOneByOneFormAUnion [
	"§4.13.1, §4.13.4: { union. next } nests a union in the next one with each footprint. A chain of twenty
	is a union like any other: valid, itself, a part of others, refused beside a footprint that it
	covers, and invalid once one of its ranges is unregistered. To be lent it is nested too deep, more
	than eight, and always was: InvalidFootprint. A chain is as long as a program makes it."
	| region buffer ranges chain lend var long |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 20 ].
	ranges := (1 to: 20) collect: [ :i | region registerRangeOf: buffer from: i length: 1 ].
	chain := OrderedCollection with: (FootprintDescriptor unionOf: { ranges first }).
	2 to: 20 do: [ :i | chain add: (FootprintDescriptor unionOf: { chain last. ranges at: i }) ].
	lend := [ :union |
		TaskScope run: [ :scope |
			[ scope fork: [ 0 ] under: (BorrowRequest exclusive: union). #lent ]
				on: InvalidFootprint
				do: [ :e | e return: #InvalidFootprint ] ] ].
	self assert: (chain allSatisfy: [ :each | each isValid ]).
	self assert: chain last = chain last.
	self deny: chain last = (chain at: 19).
	self assert: (chain last parts at: 1) == (chain at: 19).
	self assert: (chain last parts at: 2) == ranges last.
	self should: [ FootprintDescriptor unionOf: { chain last. ranges first } ] raise: InvalidFootprint.
	self assert: #lent equals: (lend value: (chain at: 9)).
	self assert: #InvalidFootprint equals: (lend value: (chain at: 10)).
	self assert: #InvalidFootprint equals: (lend value: chain last).
	long := chain last.
	1 to: 1000 do: [ :i | long := FootprintDescriptor unionOf: { long } ].
	self assert: long isValid.
	region unregister: ranges first.
	self deny: chain last isValid.
	self deny: long isValid
]

{ #category : #tests }
ConformanceOwnershipTest >> testAnEmptyFootprintIsNamedInAUnionAgainAndAgain [
	"§4.13.4 'Empty footprints': an empty range overlaps nothing, itself included, so a union names it, or a
	union of it, twice. Forty such unions, one within the other, name it more often than anybody could count,
	and nine that name the one within them a hundred times are lent. Each of them is looked at once."
	| region buffer none one var union |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 2 ].
	none := region registerRangeOf: buffer from: 1 length: 0.
	one := region registerRangeOf: buffer from: 1 length: 1.
	union := none.
	1 to: 40 do: [ :i | union := FootprintDescriptor unionOf: { union. union } ].
	self assert: union isValid.
	self assert: (FootprintDescriptor unionOf: { union. one. union }) isValid.
	self should: [ FootprintDescriptor unionOf: { one. union. one } ] raise: InvalidFootprint.
	union := none.
	1 to: 8 do: [ :i | union := FootprintDescriptor unionOf: (Array new: 100 withAll: union) ].
	union := FootprintDescriptor unionOf: { union. one }.
	TaskScope run: [ :scope |
		(scope fork: [ buffer at: 1 put: #written ] under: (BorrowRequest exclusive: union)) value.
		self
			should: [ scope fork: [ 0 ] under: (BorrowRequest exclusive: union) , (BorrowRequest exclusive: none) ]
			raise: InvalidFootprint ].
	self assert: #written equals: (buffer at: 1).
	region unregister: none.
	self deny: union isValid
]

{ #category : #tests }
ConformanceOwnershipTest >> testABorrowerAsksItsFootprintForItsPartsAlone [
	"§4.11.2, §4.15.6: the footprint of a child's own lease tells it how many parts it has. The parts lie
	in the owner's storage, which the child is not lent: reading one is OwnershipError, and so is a
	store."
	| region |
	region := OwnedRegion create.
	#(union subregion) do: [ :kind |
		| member footprint seen |
		member := region allocateDuring: [ Array new: 2 ].
		footprint := kind == #subregion
			ifTrue: [ region registerSubregionContaining: { member } ]
			ifFalse: [ FootprintDescriptor unionOf: { region registerRangeOf: member from: 1 length: 1 } ].
		seen := SharedStorage size: 3 initial: nil.
		TaskScope run: [ :scope |
			scope
				fork: [ :authority | | parts |
					parts := authority leases first footprint parts.
					seen at: 1 put: parts size.
					seen at: 2 put: ([ parts at: 1. #read ] on: OwnershipError do: [ :e | e return: #OwnershipError ]).
					seen at: 3 put: ([ parts at: 1 put: 7. #written ] on: OwnershipError do: [ :e | e return: #OwnershipError ]) ]
				under: (BorrowRequest exclusive: footprint).
			scope join ].
		self assert: 1 equals: (seen at: 1).
		self assert: #OwnershipError equals: (seen at: 2).
		self assert: #OwnershipError equals: (seen at: 3) ]
]
