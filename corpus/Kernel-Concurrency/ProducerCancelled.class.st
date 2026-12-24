"I am the cancelled-producer condition (spec §9.3, §8.8 and §4.19.3 as revised on 2026-10-19;
ADR-011 F.3 as amended): Future >> value, join and result, Task >> join and TransferReceiver >>
claim on a cancelled independent producer signal me, carrying its CancellationDescription. The
observer's cancellation domain is independent of the producer's (§8.6), so observing a
cancellation is not a cancellation of the observer: I am an ordinary, non-resumable Error that a
handler may handle — fall back, retry, report — and that, left unhandled, ends the observer with
a failure, not with cancellation; its own observers then see that failure, never a cancellation
it did not receive. Future >> exception answers me without signalling me. Cancellation directed
at the observer itself still arrives as cancellation: when one is pending as the observer finds
its producer cancelled, it is delivered instead of me — but not inside a cleanup block, where a
request is deferred and I am signalled whatever is pending (§9.3, Example47ObservingInACleanup). I
grant no cancellation authority. My escape schema carries the description, a read-only object
admissible for repeated observation, as a surviving reference. ProducerCancelled on: aDescription builds me."
Class {
	#name : #ProducerCancelled,
	#superclass : #Error,
	#instVars : [ 'cancellationDescription' ],
	#escapeSchema : { #tag : #ProducerCancelled, #delivery : #typed, #fields : { #messageText : #immutableText, #cancellationDescription : #survivingReference }, #causalLimit : 16 },
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
ProducerCancelled class >> on: aCancellationDescription [
	"The condition carrying aCancellationDescription, ready to be signalled."
	^ self new setDescription: aCancellationDescription
]

{ #category : #initialization }
ProducerCancelled >> setDescription: aCancellationDescription [
	cancellationDescription := aCancellationDescription.
	messageText := 'the producer was cancelled'
]

{ #category : #accessing }
ProducerCancelled >> cancellationDescription [
	"The safe description of the producer's cancellation (§9.8.2)."
	^ cancellationDescription
]

{ #category : #accessing }
ProducerCancelled >> description [
	^ cancellationDescription
]
