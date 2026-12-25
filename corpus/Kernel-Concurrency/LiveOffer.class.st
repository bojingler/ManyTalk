"I am the handle by which a process answers a pending offer of a child that it supervises (spec
§19.12.9; ADR-041 J.5). The child has met an exception that nobody handled, and waits at the signal,
nothing unwound, until I am answered or declined:

	producer := [ self buildReport ] futureSupervised.
	step := producer awaitOutcomeOrOffer.
	(step isKindOf: LiveOffer) ifTrue: [ step answer: #useCachedData ]

answer:, answer:with: and answer:withArguments: choose one of the restarts that my description lists;
the child goes on there as if a handler of its own had chosen it (Exception >> invokeRestart:).
decline chooses none, and the child fails as it would have without me. An offer ends once: answered
or declined after its end I signal OfferStateError. An answer that the offer does not list, or whose
arguments do not satisfy the declaration of the restart, is InvalidAnswer, an argument that may not
enter the child BoundaryViolation; both leave the offer pending.

I belong to the process that supervises alone: every boundary refuses me, and another process that
holds me nevertheless gets OwnershipError. Inside a transaction I am neither answered nor declined
(TransactionEffectError). description is the OfferDescription, which may go anywhere.

Only the runtime makes me: for awaitOutcomeOrOffer, and for the condition RestartOffered, which every
other observation of a supervised child signals."
Class {
	#name : #LiveOffer,
	#superclass : #IdentityObject,
	#instVars : [ 'record', 'description', 'owner' ],
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
LiveOffer class >> new [
	"A live offer comes from the child that makes it, never from here."
	^ self shouldNotImplement
]

{ #category : #accessing }
LiveOffer >> description [
	"The OfferDescription: what failed, and what may be chosen. Every process that holds me may ask."
	<primitive: #offerDescription>
	^ self primitiveFailed
]

{ #category : #testing }
LiveOffer >> includes: aName [
	"Whether a restart named aName is on offer."
	^ self description includes: aName
]

{ #category : #answering }
LiveOffer >> answer: aName [
	"Choose the restart aName, which takes no argument; see answer:withArguments:."
	self answer: aName withArguments: (Array new: 0)
]

{ #category : #answering }
LiveOffer >> answer: aName with: anObject [
	"Choose the restart aName, which takes one argument; see answer:withArguments:."
	self answer: aName withArguments: (Array with: anObject)
]

{ #category : #answering }
LiveOffer >> answer: aName withArguments: anArray [
	"Choose the restart aName for the waiting child (§19.12.5, §19.12.9) and go on; the child invokes
	it when it next runs. OwnershipError for another process than the supervising one,
	OfferStateError when the offer has ended, InvalidAnswer for a name that is not on offer or for
	arguments that do not satisfy its declaration, BoundaryViolation for an argument that may not
	enter the child. After any of them the child has noticed nothing."
	(self privateAnswer: aName withArguments: anArray asArray)
		ifFalse: [ OfferStateError signal: 'the offer has ended and takes no answer' ]
]

{ #category : #answering }
LiveOffer >> decline [
	"Choose nothing: the child's signal goes on as unhandled (§19.12.10). OwnershipError and
	OfferStateError as answer:withArguments:."
	self privateDecline
		ifFalse: [ OfferStateError signal: 'the offer has ended and cannot be declined' ]
]

{ #category : #private }
LiveOffer >> privateDeliver [
	"Signal me in the supervising process at a delivery point (§19.12.9; ADR-041 J.2). While this
	activation is live I am being handled and am not delivered again. A handler that leaves takes the
	activation away and me with it, still pending; when the signal comes back unanswered, resumed or
	without a handler, I am declined."
	<primitive: #deliveryMarker>
	(RestartOffered on: self) signal.
	self privateDecline
]

{ #category : #private }
LiveOffer >> privateAnswer: aName withArguments: anArray [
	"Answer me: true, or false without any effect once the offer has ended."
	<primitive: #offerAnswer>
	^ self primitiveFailed
]

{ #category : #private }
LiveOffer >> privateDecline [
	"Decline me: true, or false without any effect once the offer has ended."
	<primitive: #offerDecline>
	^ self primitiveFailed
]

{ #category : #printing }
LiveOffer >> printOn: aStream [
	aStream nextPutAll: 'a LiveOffer('; print: self description; nextPut: $)
]
