"I am an accepted borrow (spec §4.15–4.16; ADR-018 B.2, B.6): the handle a structured child
holds for a BorrowRequest its plan carried, reached through its ChildAuthority. While I live the
child accesses my footprint with my mode — exclusively, every other alias of it faulting, the
owner's included; or read-only, no alias writing (§4.15.4–4.15.6) — and the issuer's own access
to it is suspended.

return gives the authority back, after every lease issued beneath me has returned (a managed
wait the child's cancellation cannot abandon, §4.16.1); a second return is a no-op, and inside a
transaction no lease is returned explicitly (TransactionEffectError). Return is also mandatory: when my holder settles, whatever its end, every lease it still holds returns
before its outcome becomes visible (§4.16.2, §10.3). isReturned answers whether I have, footprint
what I cover. A plan admitted inside a transaction grants transaction-locally (ADR-020 H.2): my
exclusion is then real for everyone else — another execution of the transaction meets
OwnershipError, an external one waits —, and I return at my holder's establishment, by its owner,
not at its settlement (I.6).

I am runtime-protected (mt_core::layout::borrow_lease) and holder-bound: only my designated
execution may use me (§7.5, OwnershipError), and no boundary passes me. A lease of a sequential
lending (§4.16.4) reads as returned once its successor's grant is made (ADR-018 B.7)."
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
	the holder only. A second return is a no-op. Inside a transaction every return is refused with
	TransactionEffectError before effect, the grant staying in force: of an ordinary lease, of a
	transaction-local one — a member's, granted by a plan admitted there, which returns at the
	member's establishment (§4.16.5) — and of a lease returned before the transaction (§4.16.1).
	Return an ordinary lease before the transaction or after it."
	<primitive: #leaseReturn>
	^ OwnershipError signal: 'a lease is returned by its holder only'
]

{ #category : #testing }
BorrowLease >> isReturned [
	"Whether the lease has returned (a lease of an earlier sequential grant reads as returned,
	ADR-018 B.7)."
	<primitive: #leaseState>
	^ OwnershipError signal: 'a lease is inspected by its holder only'
]

{ #category : #accessing }
BorrowLease >> footprint [
	"The FootprintDescriptor the lease covers."
	<primitive: #leaseState>
	^ OwnershipError signal: 'a lease is inspected by its holder only'
]
