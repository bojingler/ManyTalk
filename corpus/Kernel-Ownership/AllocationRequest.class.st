"I describe an allocation lease (spec §4.21.2, §4.22.2–4.22.3; ADR-018 B.1, C, A9.2–A9.3): a
value a structured operation's plan carries in its one under: argument (ADR-013), whose fields
the plan resolver reads by position (mt_core::layout::allocation_request). Every structured child
already allocates under a default allocation lease in the allocation domain its invoker selected
(§4.3); I describe what differs from that default.

- destination: the RegionDescriptor of the region fresh objects will belong to — never its
  control: a request grants nothing and is deeply shareable when its descriptor is (§4.21.2) —,
  or nil for a request from a lease and for private;
- name: the Symbol the child's ChildAuthority answers the lease by (allocationNamed:), unique
  within the plan; nil for private;
- mode: nil for an ordinary lease, which its holder may redelegate to its own structured children
  (§4.22.1); #nondelegable for one it may not (nondelegable, §4.22.2: children it forks while the
  lease is selected allocate privately, and fromLease: through it is OwnershipError); #private for
  the plan element that gives the operation's children private allocation instead of a default
  lease (private, §4.21.2);
- quota: the words of fresh storage the whole lease tree may allocate (withQuota:; ADR-018 C.6,
  a corpus choice): every allocation under any lease of the tree — default leases of children
  forked under it included — charges the one counter of the root lease, its header and body
  words; an allocation it cannot cover signals ResourceExhausted in the allocating process and
  charges nothing; nil for no quota. Only the owner's request carries one (a fromLease: request
  with a quota is InvalidArgument);
- source: the AllocationLease a fromLease: request redelegates (§4.22.3), or nil. A lease is
  holder-bound, so such a request is used by its creator (§7.5).

	scope fork: [ :authority | self grow: authority ] under: (AllocationRequest into: region named: #growth).
	((AllocationRequest into: region named: #nodes) nondelegable) withQuota: 100000.
	items parallelCollect: [ :each | each scratchCopy ] under: AllocationRequest private.

Creating me reads no protected contents and grants nothing (§4.21.2): the destination's
eligibility and the names are checked at the operation's compound acceptance, where an accepted
request becomes the child's AllocationLease with a fresh subdivision of the destination
(ADR-018 C.1). My fields are my equality key. I am made in the creating process's default
allocation domain whatever allocation domain is selected, so a builder describes descendant
leases while it allocates under its own (§4.22.11)."
Class {
	#name : #AllocationRequest,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #destination, #name, #mode, #quota, #source ],
	#category : 'Kernel-Ownership'
}

{ #category : #'instance creation' }
AllocationRequest class >> destination: aDescriptorOrNil name: aSymbolOrNil mode: aModeOrNil quota: aQuotaOrNil source: aLeaseOrNil [
	"The request with every field given, made in the current process's default allocation domain
	whatever allocation domain is selected (ADR-018 C.2; WS-F3.6): a request from a lease names a
	holder-bound handle, which an explicit lease's fresh storage may not hold, and a builder
	redelegates its lease while it allocates under it (spec §4.22.11)."
	AllocationDomain current isNil ifFalse: [
		^ AllocationDomain select: nil during: [
			self destination: aDescriptorOrNil name: aSymbolOrNil mode: aModeOrNil quota: aQuotaOrNil source: aLeaseOrNil ] ].
	^ self basicNew
		setDestination: aDescriptorOrNil name: aSymbolOrNil mode: aModeOrNil quota: aQuotaOrNil source: aLeaseOrNil;
		complete
]

{ #category : #'instance creation' }
AllocationRequest class >> into: anOwnedRegionOrDescriptor named: aSymbol [
	"A lease into the region anOwnedRegionOrDescriptor (an OwnedRegion or its RegionDescriptor;
	the request keeps the descriptor), which its holder may redelegate to its structured children
	(§4.21.2, §4.22.1)."
	| descriptor |
	descriptor := (anOwnedRegionOrDescriptor isKindOf: OwnedRegion)
		ifTrue: [ anOwnedRegionOrDescriptor descriptor ]
		ifFalse: [ anOwnedRegionOrDescriptor ].
	^ self destination: descriptor name: aSymbol mode: nil quota: nil source: nil
]

{ #category : #'instance creation' }
AllocationRequest class >> fromLease: anAllocationLease named: aSymbol [
	"A lease redelegated from anAllocationLease, which must be delegable (§4.22.3): it inherits
	the source's destination and quota."
	^ self destination: nil name: aSymbol mode: nil quota: nil source: anAllocationLease
]

{ #category : #'instance creation' }
AllocationRequest class >> private [
	"The plan element of private allocation (§4.21.2; ADR-018 A9.2): each child of the operation
	receives no default allocation lease and allocates in its own process-owned region, as an
	independent child does; its allocations leave it only through a transfer (§§4.17–4.20,
	§11.9). It requests no lease, so the child's ChildAuthority names none for it; a plan names it
	at most once."
	^ self destination: nil name: nil mode: #private quota: nil source: nil
]

{ #category : #initialization }
AllocationRequest >> setDestination: aDescriptorOrNil name: aSymbolOrNil mode: aModeOrNil quota: aQuotaOrNil source: aLeaseOrNil [
	destination := aDescriptorOrNil.
	name := aSymbolOrNil.
	mode := aModeOrNil.
	quota := aQuotaOrNil.
	source := aLeaseOrNil
]

{ #category : #copying }
AllocationRequest >> nondelegable [
	"The same request restricted as nondelegable (§4.22.2; ADR-018 A9.3): its holder may not
	redelegate the lease — fromLease: through it is OwnershipError before acceptance —, and the
	structured children it forks while the lease is selected allocate privately. The owner's
	request only (InvalidArgument at the acceptance for a fromLease: request)."
	self isPrivate ifTrue: [ ^ InvalidArgument signal: 'private allocation requests no lease to restrict' ].
	^ self class destination: destination name: name mode: #nondelegable quota: quota source: source
]

{ #category : #copying }
AllocationRequest >> withQuota: words [
	"The same request with a quota of words of fresh storage for the whole lease tree (ADR-018
	C.6): descendants charge the root's counter, so a quota is never multiplied (§4.22.2); an
	allocation the counter cannot cover is ResourceExhausted and charges nothing."
	self isPrivate ifTrue: [ ^ InvalidArgument signal: 'private allocation requests no lease to bound' ].
	^ self class destination: destination name: name mode: mode quota: words source: source
]

{ #category : #accessing }
AllocationRequest >> destination [
	"The destination's RegionDescriptor, or nil for a request from a lease and for private."
	^ destination
]

{ #category : #accessing }
AllocationRequest >> name [
	"The lease's name in the plan, or nil for private."
	^ name
]

{ #category : #accessing }
AllocationRequest >> mode [
	"nil, #nondelegable or #private."
	^ mode
]

{ #category : #testing }
AllocationRequest >> isPrivate [
	"Whether I am the plan element of private allocation."
	^ mode == #private
]

{ #category : #testing }
AllocationRequest >> isNondelegable [
	^ mode == #nondelegable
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
	the process's default allocation domain whatever allocation domain is selected, as every plan
	is: a builder redelegates its lease while it allocates under it (spec §4.22.11)."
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
	self isPrivate ifTrue: [ ^ aStream nextPutAll: 'AllocationRequest private' ].
	aStream nextPutAll: 'an AllocationRequest('; print: name.
	self isNondelegable ifTrue: [ aStream nextPutAll: ', nondelegable' ].
	aStream nextPut: $)
]
