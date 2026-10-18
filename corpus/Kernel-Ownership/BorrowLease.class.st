"I am an accepted borrow (spec §4.15–4.16; ADR-018 B.2, B.6): the handle a structured child
holds for a BorrowRequest its plan carried, reached through its ChildAuthority. While I live the
child accesses my footprint with my mode — exclusively, every other alias of it faulting, the
owner's included; or read-only, no alias writing (§4.15.4–4.15.6) — and the issuer's own access
to it is suspended.

return gives the authority back, after every lease issued beneath me has returned (a managed
wait the child's cancellation cannot abandon, §4.16.1); a second return is a no-op. Return is
also mandatory: when my holder settles, whatever its end, every lease it still holds returns
before its outcome becomes visible (§4.16.2, §10.3). isReturned answers whether I have, footprint
what I cover.

I am runtime-protected (mt_core::layout::borrow_lease) and holder-bound: only my designated
execution may use me (§7.5, OwnershipError), and no boundary passes me. Not available before
ADR-018's round 1 (WS-A6): the primitives fail into their method bodies."
Class {
	#name : #BorrowLease,
	#superclass : #IdentityObject,
	#category : 'Kernel-Ownership'
}

{ #category : #'instance creation' }
BorrowLease class >> new [
	"Leases are created by the acceptance of a structured operation's plan, never directly."
	^ self shouldNotImplement
]

{ #category : #returning }
BorrowLease >> return [
	"Return the borrowed authority once every lease issued beneath it has returned (§4.16.1);
	the holder only. A second return is a no-op."
	<primitive: #leaseReturn>
	^ self error: 'BorrowLease return is not available yet (primitive #leaseReturn, ADR-018 B.6)'
]

{ #category : #testing }
BorrowLease >> isReturned [
	"Whether the lease has returned (a lease of an earlier sequential grant reads as returned,
	ADR-018 B.7)."
	<primitive: #leaseState>
	^ self error: 'BorrowLease isReturned is not available yet (primitive #leaseState, ADR-018 B.2)'
]

{ #category : #accessing }
BorrowLease >> footprint [
	"The FootprintDescriptor the lease covers."
	<primitive: #leaseState>
	^ self error: 'BorrowLease footprint is not available yet (primitive #leaseState, ADR-018 B.2)'
]
