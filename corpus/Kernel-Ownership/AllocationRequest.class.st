"I describe an allocation lease (spec §4.21.2, §4.22.2–4.22.3; ADR-018 B.1, C): a value a
structured operation's plan carries in its one under: argument (ADR-013), whose fields the plan
resolver reads by position (mt_core::layout::allocation_request).

- destination: the RegionDescriptor of the region fresh objects will belong to — never its
  control: a request grants nothing and is deeply shareable when its descriptor is (§4.21.2) —,
  or nil for a request from a lease;
- name: the Symbol the child's ChildAuthority answers the lease by (allocationNamed:), unique
  within the plan;
- depth: the redelegation depth the lease may pass on (§4.22.12): 0 for into:named:, nil for
  fromLease:named: (one less than the source lease's), or the depth given;
- quota: the words of fresh storage the whole lease tree may allocate (withQuota:; ADR-018 C.6,
  a corpus choice): every allocation under any lease of the tree charges the one counter of the
  root lease — its header and body words —, an allocation it cannot cover signals
  ResourceExhausted in the allocating process and charges nothing; nil for no quota. Only the
  owner's request carries one (a fromLease: request with a quota is InvalidArgument);
- source: the AllocationLease a fromLease: request redelegates (§4.22.3), or nil. A lease is
  holder-bound, so such a request is used by its creator (§7.5).

	scope fork: [ :authority | self grow: authority ] under: (AllocationRequest into: region named: #growth).
	(AllocationRequest into: region named: #nodes redelegationDepth: 3) withQuota: 100000.

Creating me reads no protected contents and grants nothing (§4.21.2): the destination's
eligibility, the depth and the names are checked at the operation's compound acceptance, where an
accepted request becomes the child's AllocationLease with a fresh subdivision of the destination
(ADR-018 C.1). My fields are my equality key. The runtime's acceptance of requests exists since
WS-A8, the structured operations that carry them (fork:under:, forkAll:under:, the parallel
collections and reductions) since WS-F3.6. I am made in the creating process's own region whatever
allocation domain is selected, so a builder describes descendant leases while it allocates under
its own (§4.22.11)."
Class {
	#name : #AllocationRequest,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #destination, #name, #depth, #quota, #source ],
	#category : 'Kernel-Ownership'
}

{ #category : #'instance creation' }
AllocationRequest class >> destination: aDescriptorOrNil name: aSymbol depth: aDepthOrNil quota: aQuotaOrNil source: aLeaseOrNil [
	"The request with every field given, made in the current process's own region whatever
	allocation domain is selected (ADR-018 C.2; WS-F3.6): a request from a lease names a
	holder-bound handle, which fresh storage may not hold, and a builder redelegates its lease
	while it allocates under it (spec §4.22.11, §4.22.12.5)."
	AllocationDomain current isNil ifFalse: [
		^ AllocationDomain select: nil during: [
			self destination: aDescriptorOrNil name: aSymbol depth: aDepthOrNil quota: aQuotaOrNil source: aLeaseOrNil ] ].
	^ self basicNew
		setDestination: aDescriptorOrNil name: aSymbol depth: aDepthOrNil quota: aQuotaOrNil source: aLeaseOrNil;
		complete
]

{ #category : #'instance creation' }
AllocationRequest class >> into: anOwnedRegionOrDescriptor named: aSymbol [
	"A lease into the region anOwnedRegionOrDescriptor (an OwnedRegion or its RegionDescriptor;
	the request keeps the descriptor) that may not be redelegated (§4.21.2)."
	^ self into: anOwnedRegionOrDescriptor named: aSymbol redelegationDepth: 0
]

{ #category : #'instance creation' }
AllocationRequest class >> into: anOwnedRegionOrDescriptor named: aSymbol redelegationDepth: anInteger [
	"A lease into the region that its holder may redelegate anInteger levels deep (§4.22.2)."
	| descriptor |
	descriptor := (anOwnedRegionOrDescriptor isKindOf: OwnedRegion)
		ifTrue: [ anOwnedRegionOrDescriptor descriptor ]
		ifFalse: [ anOwnedRegionOrDescriptor ].
	^ self destination: descriptor name: aSymbol depth: anInteger quota: nil source: nil
]

{ #category : #'instance creation' }
AllocationRequest class >> fromLease: anAllocationLease named: aSymbol [
	"A lease redelegated from anAllocationLease, one level less deep than it (§4.22.3)."
	^ self destination: nil name: aSymbol depth: nil quota: nil source: anAllocationLease
]

{ #category : #'instance creation' }
AllocationRequest class >> fromLease: anAllocationLease named: aSymbol redelegationDepth: anInteger [
	"A lease redelegated from anAllocationLease with the depth anInteger, which must fit the
	source's remaining depth (AllocationDelegationDepthExceeded otherwise, §4.22.12.4)."
	^ self destination: nil name: aSymbol depth: anInteger quota: nil source: anAllocationLease
]

{ #category : #initialization }
AllocationRequest >> setDestination: aDescriptorOrNil name: aSymbol depth: aDepthOrNil quota: aQuotaOrNil source: aLeaseOrNil [
	destination := aDescriptorOrNil.
	name := aSymbol.
	depth := aDepthOrNil.
	quota := aQuotaOrNil.
	source := aLeaseOrNil
]

{ #category : #copying }
AllocationRequest >> withQuota: words [
	"The same request with a quota of words of fresh storage for the whole lease tree (ADR-018
	C.6): descendants charge the root's counter, so a quota is never multiplied (§4.22.2); an
	allocation the counter cannot cover is ResourceExhausted and charges nothing."
	^ self class destination: destination name: name depth: depth quota: words source: source
]

{ #category : #accessing }
AllocationRequest >> destination [
	"The destination's RegionDescriptor, or nil for a request from a lease."
	^ destination
]

{ #category : #accessing }
AllocationRequest >> name [
	^ name
]

{ #category : #accessing }
AllocationRequest >> depth [
	"The requested redelegation depth, or nil for one less than the source lease's."
	^ depth
]

{ #category : #accessing }
AllocationRequest >> quota [
	"The quota in words, or nil."
	^ quota
]

{ #category : #accessing }
AllocationRequest >> source [
	"The redelegated AllocationLease, or nil."
	^ source
]

{ #category : #converting }
AllocationRequest >> asCapturePlan [
	"The plan that allocates as I describe and requests nothing else (ADR-013 §2), so an operation
	takes me as its under: argument and a composition as an element:
	(BorrowRequest exclusive: slots) , (AllocationRequest into: region named: #growth). Made in
	the process's own region whatever allocation domain is selected, as every plan is: a builder
	redelegates its lease while it allocates under it (spec §4.22.11)."
	AllocationDomain current isNil ifFalse: [ ^ AllocationDomain select: nil during: [ self asCapturePlan ] ].
	^ CapturePlan snapshotting: nil borrowing: nil allocating: { self }
]

{ #category : #composing }
AllocationRequest >> , aPlanOrElement [
	"The plan of my request followed by the elements of aPlanOrElement (anything that answers
	asCapturePlan): (AllocationRequest fromLease: growth named: #growth) , (BorrowRequest
	exclusiveEach: ranges)."
	^ self asCapturePlan , aPlanOrElement
]

{ #category : #printing }
AllocationRequest >> printOn: aStream [
	aStream nextPutAll: 'an AllocationRequest('; print: name; nextPut: $)
]
