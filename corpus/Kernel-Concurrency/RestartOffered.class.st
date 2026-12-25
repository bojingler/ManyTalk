"I am the condition by which an observation tells its process that a child which it supervises offers
restarts (spec §19.12.9; ADR-041 J.2): a child of futureSupervised, Task class >> executeSupervised:,
TaskScope >> forkSupervised:, parallelCollectSupervised: or of a plan that is supervised. The child
waits at the exception that nobody handled. I am signalled where the supervising process waits for it:
in value, join, exception and awaitOutcome of a future or task, in join of a scope and in value and
outcome of a scoped result, in claim of a transfer receiver, and around a parallel operation.

	[ scope join ]
		on: RestartOffered
		do: [ :offered |
			(offered includes: #useCachedData)
				ifTrue: [ offered answer: #useCachedData ]
				ifFalse: [ offered decline ] ]

answer:, answer:with:, answer:withArguments: and decline end the offer and resume me, so that the
observation goes on: the statements after them do not run. Where my signal has ended, because the
handler that kept me has left, they signal CannotReturn (§5.5.6) and the offer stays pending; my offer,
the LiveOffer, still takes the answer. When the offer has ended meanwhile, by a
cancellation of the child perhaps, they only resume, and the observation reports what became of the
child. A handler that falls off its end returns, as every handler does, and so leaves the observation
with the offer still pending; the next observation signals it again. An observation that I leave
unanswered, because no handler accepts me or one resumes me, declines the offer.

A handler that leaves a parallel operation cancels it: the other invocations are cancelled and
settled first, and a failure among them takes the place of the exit.

I am resumable, and neither an Error nor a Notification: a handler for either does not see me, one for
Exception does."
Class {
	#name : #RestartOffered,
	#superclass : #Exception,
	#instVars : [ 'offer' ],
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
RestartOffered class >> on: aLiveOffer [
	^ self new setOffer: aLiveOffer
]

{ #category : #accessing }
RestartOffered >> offer [
	"The LiveOffer, to be answered here or later in this process."
	^ offer
]

{ #category : #accessing }
RestartOffered >> description [
	"The OfferDescription: what failed, and what may be chosen."
	^ offer description
]

{ #category : #testing }
RestartOffered >> includes: aName [
	"Whether a restart named aName is on offer."
	^ offer includes: aName
]

{ #category : #testing }
RestartOffered >> isResumable [
	^ true
]

{ #category : #answering }
RestartOffered >> answer: aName [
	"Choose the restart aName, which takes no argument, and go on observing."
	self answer: aName withArguments: (Array new: 0)
]

{ #category : #answering }
RestartOffered >> answer: aName with: anObject [
	"Choose the restart aName, which takes one argument, and go on observing."
	self answer: aName withArguments: (Array with: anObject)
]

{ #category : #answering }
RestartOffered >> answer: aName withArguments: anArray [
	"Choose the restart aName for the waiting child and go on observing (§19.12.9). No effect on an
	offer that has ended. An answer that is refused (LiveOffer >> answer:withArguments:) signals here
	and leaves the offer pending."
	self requireSignal.
	offer privateAnswer: aName withArguments: anArray asArray.
	self resume: nil
]

{ #category : #answering }
RestartOffered >> decline [
	"Choose nothing and go on observing: the child fails. No effect on an offer that has ended."
	self requireSignal.
	offer privateDecline.
	self resume: nil
]

{ #category : #handling }
RestartOffered >> defaultAction [
	"Nobody answers: the observation goes on and declines the offer (LiveOffer >> privateDeliver)."
	^ nil
]

{ #category : #private }
RestartOffered >> requireSignal [
	"Signal now, before any effect on the offer, what resume: would signal after it: CannotReturn when my
	signal has ended or is another process's (§19.12.9, §5.5.6). Allocates nothing: the handler may have
	sealed the selected region."
	<primitive: #exceptionResume>
	^ self signalNotActive: #'answer: or decline'
]

{ #category : #private }
RestartOffered >> setOffer: aLiveOffer [
	offer := aLiveOffer
]
