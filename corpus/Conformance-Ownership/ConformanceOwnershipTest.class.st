"Conformance tests for the stage-1 slice of the ownership protocol (spec §4.12–4.13): region
creation (§4.12.1), the allocation domain and its restoration on normal return, exception and
non-local return (§4.12.2), all-or-none batch registration of ranges (§4.13.3, F-34.3-015) and
the invalidation of range descriptors by a structural mutation of the containing object
(§4.13.4, F-34.3-016; the mutation is Object>>basicResize:), and empty footprints, which overlap
nothing (§4.13.4). Membership of an object in a region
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
