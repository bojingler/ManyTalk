"I am the result handle of one fork of a TaskScope (spec §10.3; ADR-018 E.7 as amended): what
fork: and fork:under: answer. Once my fork has settled — it has a terminal outcome and its
authority has returned, whether or not the scope has begun settling —, value answers a succeeded
fork's result, and a failed or cancelled fork signals NoResult: an observation error carrying the
fork's outcome, never a new child failure and never the aggregate again. outcome answers the
fork's Outcome as data (§9.8). Before my fork has settled, both wait for it — a cancellation
point, which neither closes the scope nor begins its settlement, so the owner may consume a
result while the fork's siblings still run and fork more children afterwards (the Foundation
revision of 2026-10-19). state and isSettled tell without waiting. An early observation changes
nothing of the scope's arbitration: a later sibling failure still fails the scope at its join,
and what the owner did with an observed result stays done. A result observed early may refer to
storage another fork still borrows; the owner reaches it once that fork has returned its
authority.

A child's result was validated at its result assembly for the scope's owner (validate_result,
ADR-018 B.4): values, shareable and protocol objects, and references into storage the owner may
access once the child's grants are returned pass; a child-private object failed the child with a
BoundaryViolation (§10.3: borrowed authority must not escape).

My first four slots are those of a Future — the child's record, the state, the outcome and the
origin of a packed minimal failure — so settlement publishes into both alike; then the scope,
the fork's position and the owner (mt_core::layout::scoped_result). I am runtime-protected and
owner-bound like my scope (§10.9): every observation checks the owner first."
Class {
	#name : #ScopedResult,
	#superclass : #IdentityObject,
	#category : 'Kernel-Structured'
}

{ #category : #'instance creation' }
ScopedResult class >> new [
	"Scoped results are created by TaskScope >> fork: and its variants, never directly."
	^ self shouldNotImplement
]

{ #category : #observing }
ScopedResult >> value [
	"The fork's result once the fork has settled, waiting for it before (a cancellation point);
	NoResult for a failed or cancelled fork (§10.3). The wait signals the offers of every supervised
	fork of the scope (RestartOffered, §19.12.12).

	The result was examined when the fork settled, what it reaches was not (§4.21.5, §7.5):

		scope fork: [ OwnedRegion create allocateDuring: [ Widget new ] ]
		scope fork: [ { OwnedRegion create allocateDuring: [ Widget new ] } ]

	The first fork fails with BoundaryViolation, and I signal NoResult. The second succeeds, I answer
	the array, and every access to its widget is an OwnershipError for good, since the region ended
	with the fork. An AccessSuspended is another matter: what I answered is still lent to a sibling
	and comes back. Write instead: no region, so that the widget is the owner's; or a completed value;
	or, for a unit of its own, parallelCollectTransfer: (§33.6; Example39WrappedPrivateResult)."
	<primitive: #scopedResultValue>
	^ self privateDeliverOffers value
]

{ #category : #observing }
ScopedResult >> outcome [
	"The fork's Outcome as data once the fork has settled, waiting for it before (§9.8, §10.3); the
	wait signals offers as that of value does."
	<primitive: #scopedResultOutcome>
	^ self privateDeliverOffers outcome
]

{ #category : #private }
ScopedResult >> privateDeliverOffers [
	"My owner waits for my fork, in a scope with supervised forks (§19.12.12; ADR-041 J.1): signal
	their offers here, one at a time, whichever fork makes them, until mine has settled."
	| var offer |
	[ (offer := self privateAwaitOffer: false) isNil ] whileFalse: [ offer privateDeliver ]
]

{ #category : #private }
ScopedResult >> privateAwaitOffer: aBoolean [
	"Wait for an offer of a supervised fork of the scope or for the settlement of my fork and answer
	the LiveOffer or nil; with aBoolean also an offer that is being handled further down."
	<primitive: #offerAwait>
	^ self primitiveFailed
]

{ #category : #testing }
ScopedResult >> state [
	"Without waiting: #pending until the fork has settled, then #completed, #failed or
	#cancelled (§10.3)."
	<primitive: #scopedResultState>
	^ self primitiveFailed
]

{ #category : #testing }
ScopedResult >> isSettled [
	"Whether the fork has settled, so that value and outcome answer without waiting."
	^ self state ~~ #pending
]
