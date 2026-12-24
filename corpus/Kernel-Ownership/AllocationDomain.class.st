"I am the dynamic default allocation domain of the current logical process (spec §4.3, §4.12.2):
where mutable objects are allocated unless an operation selects another — the process's own region
for a root, an independent child, a turn or a structured child with private allocation, and for
every other structured child the fresh storage of its default allocation lease in the domain its
invoker selected (ADR-018 A9.1), which defaultLease answers a handle of (OwnershipError for a
process without one). current answers the selected authority (a RegionControl, or an AllocationLease
its holder selected, §4.21.4) or nil for the default domain. select:during: makes the binding active immediately before the body begins
and restores the previous binding on every exit (normal return, exception, non-local return,
cancellation) through ensure:; the body may suspend; restoring never undoes completed
allocations. Selecting requires allocation authority (the owner's control or a live lease), is
rejected for a sealed region before any allocation, and is transactional.

A process may seal the region it selected (TransferUnit define:) and hand it over while it is
selected. The selection stays in force, and every allocation into the region is refused before it
is made: with RegionSealed until the owner's unseal, with OwnershipError once the region is no
longer the process's. Structured children, which would allocate in the region, are refused the
same way before one starts. Values (numbers, Associations, completed Strings), blocks, handles and
what a future answers are no members of a region and are made as ever, and an exception goes to the
process's default domain then, so that a refusal can be signalled and handled. Everything else is
refused, whoever's code asks for it: printString and a concatenation, whose builder is allocated,
and the Array that send:with: makes of its argument. Make such an Array before define: and pass it
to send:withArguments:. The set of on: RegionSealed, OwnershipError do: is allocated as well: a
handler for it written inside the block is refused before the protected block starts, so make the
set before (refusals := RegionSealed, OwnershipError) and write on: refusals do: inside. A handler
runs before the selection is left, one outside the block too (Exception return: leaves it); one that
reports a failure makes the report with AllocationDomain reporting: [ ... ], which goes to the
default domain where the selected one refuses.

I have no instances; OwnedRegion allocateDuring: is the usual entry point."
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
	"The selected allocation authority of the current process, or nil for its default domain."
	<primitive: #allocationDomainCurrent>
	self primitiveFailed
]

{ #category : #testing }
AllocationDomain class >> admitsAllocation [
	"Whether an allocation made now would be admitted (§4.12.2): false while a transfer unit seals
	the selected region and once the region is no longer the process's; true without a selection.
	The runtime's own decision, asked without allocating; a lease's quota plays no part."
	<primitive: #allocationDomainAdmits>
	self primitiveFailed
]

{ #category : #accessing }
AllocationDomain class >> defaultLease [
	"A handle of the current process's default allocation lease (§4.21.4; ADR-018 A9.4), through
	which it establishes temporary footprints over its own fresh storage (§4.23.2). It confers no
	ability to end the lease (§4.21.9). OwnershipError for a process that holds none: a child with
	private allocation, and a root, an independent child or a turn, which allocate in a region of
	their own (§4.3). Each call answers a new holder-bound handle."
	<primitive: #allocationDomainDefaultLease>
	self primitiveFailed
]

{ #category : #selecting }
AllocationDomain class >> reporting: aBlock [
	"The value of aBlock, which reports on code that failed, from a handler or a cleanup. Those run on
	the signaller's stack, under the domain that code selected: while it admits allocations aBlock
	runs in it, like everything the program does there; while it refuses them (admitsAllocation),
	aBlock runs in the process's default domain, since the report would end in the refusal and hide
	the failure. Decided once, before aBlock begins."
	^ self admitsAllocation
		ifTrue: [ aBlock value ]
		ifFalse: [ self select: nil during: aBlock ]
]

{ #category : #selecting }
AllocationDomain class >> select: anAuthority during: aBlock [
	"Evaluate aBlock with anAuthority (a RegionControl, an allocation lease, or nil for the
	process's own region) as the default allocation domain. The runtime reads anAuthority in my
	activations: an allocation lease is in use, and is not returned, while one of them holds it
	(§4.21.9)."
	| previous |
	previous := self current.
	self privateSelect: anAuthority.
	^ aBlock ensure: [ self privateRestore: previous ]
]

{ #category : #private }
AllocationDomain class >> privateRestore: anAuthorityOrNil [
	"Make anAuthorityOrNil, the domain that was current when select:during: began, current again
	(§4.12.2: every exit restores the previous domain). The same primitive as privateSelect:, which
	by this selector takes a region back even when aBlock sealed it or handed it over: as before
	the inner selection, each allocation into it is then refused, with RegionSealed or
	OwnershipError."
	<primitive: #allocationDomainSelect>
	^ OwnershipError signal: 'no allocation authority to restore'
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
