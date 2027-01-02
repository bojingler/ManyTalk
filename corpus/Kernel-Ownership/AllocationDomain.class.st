"I am the dynamic default allocation domain of the current logical process (spec §4.3, §4.12.2):
where mutable objects are allocated unless an operation selects another — the process's own region
for a root, an independent child, a turn or a structured child with private allocation; the shared
region that its invoker had selected for a child of such an operation (§4.21.2); and for every other
structured child the fresh storage of its default allocation lease in the domain its
invoker selected (ADR-018 A9.1), which defaultLease answers a handle of (OwnershipError for a
process without one). current answers the selected authority (a RegionControl, or an AllocationLease
its holder selected, §4.21.4) or nil for the default domain. select:during: makes the binding active
immediately before the body begins and restores the previous binding on every exit (normal return,
exception, non-local return, cancellation) through ensure:; the body may suspend; restoring never
undoes completed allocations. Selecting requires allocation authority (the owner's control, a shared
region or a live lease) and is transactional.

The selection receives what the process builds, never what it runs on (§4.12.2, §4.14.5): blocks
with their variables, contexts and exceptions, whoever creates them, go to the process's working
domain, the default domain it has with nothing selected, and its own region where that is a shared
one (workingDuring:). So do an exception's copy, a future's
outcome and the descriptions of failures. What an exception's initialize allocates besides the
exception follows the selection.

A process may select a region that is sealed or lent, seal the region it selected (TransferUnit
define:), hand it over or lend it. The selection stays in force, and every ordinary allocation into
the region is refused before it is made:

- with RegionSealed while a transfer unit seals it, until the owner's unseal;
- with OwnershipError once the region is no longer the process's;
- with AccessSuspended while a borrow covers the whole region: an exclusive one for everybody but
  its holder, a read-only one for everybody. In a shared region it does not matter who lent it. The
  allocation succeeds again once the borrow has returned, and for a shared region waits for that
  inside SharedRegion awaitAccessDuring:. A borrow of a range or of a subregion refuses nothing.

Structured children, which would allocate in an owned region, are refused before one starts, for a
lent region with BorrowConflict. Values (numbers, Associations, completed Strings) and handles are
no members of a region and are made as ever. Everything else is refused, whoever's code asks for
it: printString and a concatenation, whose builder is allocated, and the Array that send:with: makes
of its argument. Make such an Array before define: and pass it to send:withArguments:. The set of
on: RegionSealed, OwnershipError do: is allocated as well: a handler for it written inside the block
is refused before the protected block starts, so make the set before (refusals := RegionSealed,
OwnershipError) and write on: refusals do: inside. A handler runs before the selection is left, one
outside the block too (Exception return: leaves it); one that reports a failure makes the report
with AllocationDomain reporting: [ ... ], which goes to the working domain where the selected one
refuses.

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
AllocationDomain class >> isWorkingDomain [
	"Whether what the process makes now goes where its blocks and exceptions go whatever is selected: to its working domain
	(§4.14.5). That is so as long as nothing is selected, but for a child under direct shared allocation (§4.21.2), which makes
	its objects in the shared region then."
	<primitive: #allocationDomainCurrent>
	self primitiveFailed
]

{ #category : #testing }
AllocationDomain class >> admitsAllocation [
	"Whether an ordinary allocation made now would be admitted (§4.12.2): false while a transfer
	unit seals the selected region, once the region is no longer the process's, and while a borrow
	of the whole region excludes the process; true without a selection. The runtime's own decision,
	asked without allocating; a lease's quota plays no part. The manager of a shared region may lend
	it at any time, so for a selected shared region the answer is true of this moment alone. It is false
	too where the allocation would wait (SharedRegion awaitAccessDuring:), and comes without a wait."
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
	aBlock runs in the process's working domain, since the report would end in the refusal and hide
	the failure. Decided once, before aBlock begins."
	^ self admitsAllocation
		ifTrue: [ aBlock value ]
		ifFalse: [ self workingDuring: aBlock ]
]

{ #category : #selecting }
AllocationDomain class >> workingDuring: aBlock [
	"The value of aBlock, whose objects go to the process's working domain (§4.14.5), which nobody can lend or seal, whatever is
	selected: for what belongs to the process and may refer to its blocks."
	^ self select: #working during: aBlock
]

{ #category : #selecting }
AllocationDomain class >> select: anAuthority during: aBlock [
	"Evaluate aBlock with anAuthority (a RegionControl, an allocation lease, or nil for the
	process's own region) as the default allocation domain. The runtime reads anAuthority in my
	activations: an allocation lease is in use, and is not returned, while one of them holds it
	(§4.21.9). The selection is part of what ensure: protects, so that nothing comes between the two:
	neither an aBlock that is no block nor a cancellation leaves the domain selected (§4.12.2).
	aBlock is sent ensure: and not value, which an Association, a future and others answer too: what
	is no block is refused."
	| previous |
	previous := self current.
	^ [ self privateSelect: anAuthority. aBlock ensure: [ ] ] ensure: [ self privateRestore: previous ]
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
	"Make anAuthorityOrNil the current allocation domain. Fails with OwnershipError (no allocation
	authority: a region the process does not own, or no longer) or TransactionEffectError. A region
	that is sealed or lent is selected like any other, and each allocation into it is refused
	(§4.12.2). An AllocationLease is selected for its designated holder only, while it lives; the
	primitive itself signals OwnershipError or RegionSealed for one (ADR-018 C.2)."
	<primitive: #allocationDomainSelect>
	^ OwnershipError signal: 'no allocation authority for ', anAuthorityOrNil printString
]
