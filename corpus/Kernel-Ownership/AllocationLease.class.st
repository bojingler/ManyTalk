"I am an accepted allocation lease (spec §4.21–4.23; ADR-018 C): the handle a structured child
holds for an AllocationRequest its plan carried, reached through its ChildAuthority. I own a
fresh subdivision of my destination region: every object the program allocates in
allocateDuring: — constructors included — carries its tag and belongs to the destination from
allocation onward (§4.21.4–4.21.5), while only my holder reaches it, through every alias, until I
return (§4.21.6). A reference stored into fresh or borrowed storage is validated for the
destination's domain before the store (§4.21.7): a store of a child-private object fails with
BoundaryViolation, by a bytecode, a constructor or a primitive's fill (a shallowCopy, a growing
collection). The objects the runtime creates for the execution itself — blocks, contexts, the
exceptions it signals and every exception the program creates in the block, a
doesNotUnderstand: message, the capability objects of a region created there, the values it
completes at once — stay in my holder's own region (ADR-018 C.2), so nothing that holds the
holder's private state becomes destination-owned.

An allocation in allocateDuring: that the tree's quota cannot cover, or that the heap refuses,
signals ResourceExhausted in the allocating process — an exception like any other, which a
handler may catch and after which cleanups run as usual (ADR-018 C.6); for the heap's refusal the
holder keeps one instance reserved, allocated when it selects me.

I may be redelegated as deep as remainingRedelegationDepth says (AllocationRequest fromLease:,
§4.22): the leases issued beneath me return first, and when one returns its fresh objects
consolidate into mine, the outermost into the destination and its owner (§4.22.6), without
relabelling an object. temporaryDisjointRangesOf:specifications: and temporarySlotsOf:indices:
establish temporary footprints over an object of my fresh storage, all or none, borrowable by my
children and invalid once I return (§4.23).

return gives the lease back after its descendants returned; it is mandatory at my holder's
settlement (§4.16.2). I am runtime-protected (mt_core::layout::allocation_lease) and
holder-bound: only my designated execution may use me (§7.5), and no boundary passes me. The
runtime grants and returns leases since WS-A8; structured operations hand them to their children
from WS-F3's round 2."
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
	"Evaluate aBlock with the receiver as the default allocation domain (§4.21.4): the holder
	only, while the lease lives."
	^ AllocationDomain select: self during: aBlock
]

{ #category : #returning }
AllocationLease >> return [
	"Return the lease once every lease issued beneath it has returned (§4.16.1, §4.22.6): the
	holder only (OwnershipError), waiting for the descendants with cancellation deferred until the
	return ends; the storage it allocated consolidates into the issuing lease, or into the
	destination and its owner. Returning a lease selected as the allocation domain is
	BorrowConflict: the binding ends first. A second return is a no-op."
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

{ #category : #accessing }
AllocationLease >> remainingRedelegationDepth [
	"The accepted remaining redelegation depth (§4.22.12.3), for the holder only and while the
	lease lives (OwnershipError otherwise). Creating siblings does not decrease it."
	<primitive: #leaseState>
	^ self primitiveFailed
]

{ #category : #'temporary footprints' }
AllocationLease >> temporaryDisjointRangesOf: anObject specifications: specifications [
	"Establish temporary range footprints over anObject, an object of the lease's current fresh
	storage (consolidated storage included, a live descendant's excluded), one per { first. count }
	specification of 1-based indexed slots, all or none; answers their FootprintDescriptors
	(§4.23.4). The holder only (OwnershipError); InvalidFootprint for an object outside the fresh
	storage or malformed, out-of-range or overlapping specifications; BorrowConflict where a live
	grant covers a slot. Describing lends nothing: borrow the descriptors through a plan."
	<primitive: #leaseTemporaryFootprints>
	^ self primitiveFailed
]

{ #category : #'temporary footprints' }
AllocationLease >> temporarySlotsOf: anObject indices: indices [
	"Establish one temporary footprint per named reference slot of anObject — 1-based, the
	instVarAt: index — all or none (§4.23.3-4.23.4), as temporaryDisjointRangesOf:specifications:
	does for ranges; each a #slot FootprintDescriptor."
	<primitive: #leaseTemporaryFootprints>
	^ self primitiveFailed
]
