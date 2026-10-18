"I am the dynamic default allocation domain of the current logical process (spec §4.3, §4.12.2):
the region in which mutable objects are allocated unless an operation selects another. current
answers the selected authority (a RegionControl, or an AllocationLease its holder selected,
§4.21.4) or nil for the process's own region. select:during: makes the binding active immediately before the body
begins and restores the previous binding on every exit (normal return, exception, non-local
return, cancellation) through ensure:; the body may suspend; restoring never undoes completed
allocations. Selecting requires allocation authority (the owner's control or a live lease), is
rejected for a sealed region before any allocation, and is transactional. I have no instances;
OwnedRegion allocateDuring: is the usual entry point."
Class {
	#name : #AllocationDomain,
	#superclass : #IdentityObject,
	#category : 'Kernel-Ownership'
}

{ #category : #'instance creation' }
AllocationDomain class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
AllocationDomain class >> current [
	"The selected allocation authority of the current process, or nil for its own region."
	<primitive: #allocationDomainCurrent>
	self primitiveFailed
]

{ #category : #selecting }
AllocationDomain class >> select: anAuthority during: aBlock [
	"Evaluate aBlock with anAuthority (a RegionControl, an allocation lease, or nil for the
	process's own region) as the default allocation domain."
	| previous |
	previous := self current.
	self privateSelect: anAuthority.
	^ aBlock ensure: [ self privateSelect: previous ]
]

{ #category : #private }
AllocationDomain class >> privateSelect: anAuthorityOrNil [
	"Make anAuthorityOrNil the current allocation domain. Fails with RegionSealed (a sealed
	destination: a transfer unit seals the region, §4.17.1, and nothing is allocated into it
	until unseal or a transfer; the body derives it from the descriptor), OwnershipError (no
	allocation authority) or TransactionEffectError. An AllocationLease is selected for its
	designated holder only, while it lives; the primitive itself signals OwnershipError or
	RegionSealed for one (ADR-018 C.2)."
	<primitive: #allocationDomainSelect>
	((anAuthorityOrNil isKindOf: RegionControl) and: [ anAuthorityOrNil descriptor isSealed ])
		ifTrue: [ ^ RegionSealed signal: 'the region is sealed into a transfer unit: no allocation into it' ].
	^ OwnershipError signal: 'no allocation authority for ', anAuthorityOrNil printString
]
