"I am an allocation lease (spec §4.21–4.23; ADR-018 C, A9): the handle a structured child holds
for the fresh storage it allocates in another execution's ownership domain. Every structured child
allocates under its default allocation lease, in the allocation domain its invoker selected when
the child was accepted (§4.3): AllocationDomain defaultLease answers a handle of it (kind
#default). An AllocationRequest of the child's plan adds an explicit lease, reached through its
ChildAuthority (allocationNamed:) and selected with allocateDuring:.

Every object the program allocates in my fresh storage — constructors included — belongs to the
destination from allocation onward (§4.21.4–4.21.5), while only my holder reaches it, through every
alias, until I return (§4.21.6); then it consolidates into the lease I descend from, or into the
destination and its owner (§4.22.6), without relabelling an object. Under an explicit lease, a
reference stored into my fresh storage or into borrowed storage is validated for the
destination's domain before the store (§4.21.7): a store of a child-private object fails with
BoundaryViolation, by a bytecode, a constructor or a primitive's fill (a shallowCopy, a growing
collection). Under a default lease the child stores into its own storage as into any storage it
owns (§4.21.5), and the objects the runtime creates for its execution — blocks, the exceptions it
creates or signals, a doesNotUnderstand: message — are allocated there too; under an explicit
lease they stay in the holder's default domain, so nothing that holds the holder's private state
becomes the explicit destination's.

An allocation that the tree's quota cannot cover, or that the heap refuses under a lease, signals
ResourceExhausted in the allocating process — an exception like any other, which a handler may
catch and after which cleanups run as usual (ADR-018 C.6); for the heap's refusal the holder keeps
one instance reserved.

I may be redelegated unless my owner restricted me as nondelegable (isDelegable, §4.22.2): a child
my holder forks while I am selected receives its default lease beneath me, and AllocationRequest
fromLease: names a further one; the leases beneath me return first. temporaryDisjointRangesOf:
specifications: and temporarySlotsOf:indices: establish temporary footprints over an object of my
fresh storage, all or none, borrowable by my holder's children and invalid once I return (§4.23).

return gives an explicit lease back after its descendants returned; it is mandatory at my holder's
settlement (§4.16.2). My holder cannot return me while it is running on me (§4.21.9): a default
lease never, since its fresh storage is the holder's working heap, and an explicit one not while an
allocateDuring: of it has not ended, while the holder evaluates a block that lies in my fresh
storage — a settled descendant's —, or while it signals or handles an exception that does. Such a
return signals OwnershipError and changes nothing; end the body first, then return me. I am runtime-protected
(mt_core::layout::allocation_lease) and holder-bound: only my designated execution may use me
(§7.5), and no boundary passes me."
Class {
	#name : #AllocationLease,
	#superclass : #IdentityObject,
	#category : 'Kernel-Ownership'
}

{ #category : #'instance creation' }
AllocationLease class >> new [
	"Leases are created by the acceptance of a structured operation's plan, never directly."
	^ self shouldNotImplement
]

{ #category : #allocating }
AllocationLease >> allocateDuring: aBlock [
	"Evaluate aBlock with the receiver as the allocation domain (§4.21.4): the holder only, while
	the lease lives. A default lease is the holder's allocation domain anyway; this selects it again
	inside another selection."
	^ AllocationDomain select: self during: aBlock
]

{ #category : #returning }
AllocationLease >> return [
	"Return the lease once every lease issued beneath it has returned — the default leases of the
	children forked under it included (§4.16.1, §4.22.6): the holder only (OwnershipError),
	waiting for the descendants with cancellation deferred until the return ends; the storage it
	allocated consolidates into the issuing lease, or into the destination and its owner. A second
	return is a no-op. OwnershipError, the lease untouched, for a default lease, which returns at its
	holder's settlement alone, and for an explicit one the holder is running on (§4.21.9): inside an
	allocateDuring: of it, whatever an inner one selects, or while a block or an active exception in
	its fresh storage is in use. Inside a transaction TransactionEffectError before effect, whatever
	the lease and even a returned one (§4.16.1), as for a BorrowLease."
	<primitive: #leaseReturn>
	^ self primitiveFailed
]

{ #category : #testing }
AllocationLease >> isReturned [
	"Whether the lease has returned (the holder only, as every message here)."
	<primitive: #leaseState>
	^ self primitiveFailed
]

{ #category : #accessing }
AllocationLease >> destination [
	"The RegionDescriptor of the destination region."
	<primitive: #leaseState>
	^ self primitiveFailed
]

{ #category : #testing }
AllocationLease >> isDelegable [
	"Whether the holder may redelegate the lease (§4.22.2): false for one its owner restricted as
	nondelegable. A default lease is delegable."
	<primitive: #leaseState>
	^ self primitiveFailed
]

{ #category : #testing }
AllocationLease >> isDefault [
	"Whether this is the holder's default allocation lease (§4.3; ADR-018 A9.4)."
	<primitive: #leaseState>
	^ self primitiveFailed
]

{ #category : #'temporary footprints' }
AllocationLease >> temporaryDisjointRangesOf: anObject specifications: specifications [
	"Establish temporary range footprints over anObject, an object of the lease's current fresh
	storage (consolidated storage included, a live descendant's excluded), one per { first. count }
	specification of 1-based indexed slots, all or none; answers their FootprintDescriptors
	(§4.23.4). The specifications and each pair are Arrays or array literals. The holder only (OwnershipError); InvalidFootprint for an object outside the fresh
	storage or malformed, out-of-range or overlapping specifications; BorrowConflict where a live
	grant covers a slot. Describing lends nothing: borrow the descriptors through a plan. Inside a
	transaction only over a lease of the transaction itself — a member's transaction-local or
	default lease, whose fresh storage it lends to its nested members (§4.23.8; ADR-020 H.5) —,
	the footprints invalid once the lease returns or the execution or atomicNested: layer that
	established them is discarded; over a lease held from outside the transaction,
	TransactionEffectError before effect (D35, question 8)."
	<primitive: #leaseTemporaryFootprints>
	^ self primitiveFailed
]

{ #category : #'temporary footprints' }
AllocationLease >> temporarySlotsOf: anObject indices: indices [
	"Establish one temporary footprint per named reference slot of anObject — 1-based, the
	instVarAt: index — all or none (§4.23.3-4.23.4), as temporaryDisjointRangesOf:specifications:
	does for ranges — inside a transaction too, over the transaction's own leases only —; each a
	#slot FootprintDescriptor."
	<primitive: #leaseTemporaryFootprints>
	^ self primitiveFailed
]
