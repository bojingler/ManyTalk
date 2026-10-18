"I am the result handle of one fork of a TaskScope (spec §10.3; ADR-018 E.7): what fork: and
fork:under: answer. value before the scope has settled signals ScopeStateError; after it, a
succeeded child answers its result, and a failed or cancelled one signals NoResult — an
observation error carrying the child's outcome, never a new child failure and never the
aggregate again. outcome answers the child's Outcome as data (§9.8).

A child's result was validated at its result assembly for the scope's owner (validate_result,
ADR-018 B.4): values, shareable and protocol objects, and references into storage the owner may
access once the child's grants are returned pass; a child-private object failed the child with a
BoundaryViolation (§10.3: borrowed authority must not escape).

My first four slots are those of a Future — the child's record, the state, the outcome and the
origin of a packed minimal failure — so settlement publishes into both alike; then the scope,
the fork's position and the owner (mt_core::layout::scoped_result). I am runtime-protected and
owner-bound like my scope (§10.9): every observation checks the owner first. Not available
before ADR-018's round 1 (WS-F3)."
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
	"The child's result once the scope has settled; ScopeStateError before, NoResult for a
	failed or cancelled child (§10.3)."
	<primitive: #scopedResultValue>
	^ self error: 'ScopedResult value is not available yet (primitive #scopedResultValue, ADR-018 E.7)'
]

{ #category : #observing }
ScopedResult >> outcome [
	"The child's Outcome as data once the scope has settled (§9.8, §10.3); ScopeStateError
	before."
	<primitive: #scopedResultOutcome>
	^ self error: 'ScopedResult outcome is not available yet (primitive #scopedResultOutcome, ADR-018 E.7)'
]
