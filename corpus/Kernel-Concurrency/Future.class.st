"I am the observation handle of an independent child (spec §8.11.3, §9; ADR-011 C.2, C.5): a
runtime-protected object whose slots — the pending child's ledger index, the state (#pending
#completed #failed #cancelled), the terminal outcome and the handle kind (#future or #task) —
are reached only by the future* primitives (mt_core::layout::future_object). While the child is
pending, its record in the admission ledger carries the obligation; settlement copies the
terminal outcome into me and frees the record, so a settled future needs no record (§27.6.8).

Observation is repeatable (§9.3): value, join and result answer the result or re-deliver the
failure every time, and for a cancelled producer signal ProducerCancelled carrying its
CancellationDescription — an ordinary failure of the observer, never its cancellation (§9.3 and
§8.8 as revised on 2026-10-19), unless the observer's own cancellation is pending, which is then
delivered instead; exception answers the failure or the condition without signalling it;
awaitOutcome answers an Outcome as data and never signals (§9.8). A failure arrives as the
trusted encoder published it (§9.7, §19.11; ADR-011 F): value signals a fresh, non-resumable
reconstruction of the producer's exception when its class declares a typed escape schema
(F-34.3-176, F-34.3-185) and IndependentFailure carrying the FailureDescription otherwise
(F-34.3-182); a result that is not admissible for repeated sharing is a BoundaryViolation
(§9.4). I grant nothing beyond observation — cancel and cancellation fail with OwnershipError
before inspecting anything (§8.11.8), there is no path from me to a Task or a
CancellationCapability (§8.11.5, F-34.3-131) — and I pass every boundary as a repeatedly
shareable protocol object (ADR-011 C.5). Creation is the childCreate primitive behind
BlockClosure >> future, futureUnder:, futureTransferTo: and futureTransferTo:under: (one
CapturePlan per operation, ADR-013; the last two answer the TransferReceiver, §8.11.3, and my
result is nil: the exclusive result moves through the receiver, §9.5).

The producer may be supervised (BlockClosure >> futureSupervised; §19.12.8): when nobody handles an
exception in it and restarts are on offer, it waits for the process that created it to choose one.
Every observation of mine that waits in that process signals RestartOffered then;
awaitOutcomeOrOffer answers the LiveOffer as data. Every other process waits for the outcome and
learns nothing of offers.

Waiting on me is a cancellation point for the observer (§9.8.3): a cancellation accepted
against the observer leaves the wait unperformed and does not cancel the producer."
Class {
	#name : #Future,
	#superclass : #IdentityObject,
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
Future class >> new [
	"Futures are created by the childCreate primitive (BlockClosure >> future), never directly."
	^ self shouldNotImplement
]

{ #category : #accessing }
Future >> state [
	"#pending, #completed, #failed or #cancelled (a Level 0 observation barrier)."
	<primitive: #futureState>
	self primitiveFailed
]

{ #category : #testing }
Future >> isPending [
	^ self state == #pending
]

{ #category : #watching }
Future >> watchSettlement [
	"Whether I am settled already; otherwise register the active process, once, so that my settlement signals it — raises its event count and wakes it (slice WS-K89; Processor eventCount, awaitEventAfter:forMillis:) — and answer false. A process that waits for several inputs without polling watches the futures among them so. Fails outside the scheduler and inside a transaction (TransactionEffectError)."
	<primitive: #futureWatch>
	self primitiveFailed
]

{ #category : #testing }
Future >> isCompleted [
	^ self state == #completed
]

{ #category : #testing }
Future >> isFailed [
	^ self state == #failed
]

{ #category : #testing }
Future >> isCancelled [
	^ self state == #cancelled
]

{ #category : #observing }
Future >> value [
	"Park while pending; then answer the result, signal the producer's failure (a typed
	reconstruction, or IndependentFailure carrying the FailureDescription, ADR-011 F.3) or signal
	ProducerCancelled carrying its CancellationDescription (§9.3). Repeatable (§9.3). In the process
	that supervises the producer the wait signals its offers (RestartOffered, §19.12.12)."
	<primitive: #futureValue>
	^ self privateDeliverOffers value
]

{ #category : #observing }
Future >> join [
	^ self value
]

{ #category : #observing }
Future >> result [
	^ self value
]

{ #category : #observing }
Future >> exception [
	"Park while pending; then nil for a completed producer, the failure without delivering it
	for a failed one — a fresh, non-resumable reconstruction when the description is typed,
	the FailureDescription itself otherwise (ADR-011 F.3) — and a fresh ProducerCancelled, not
	signalled, for a cancelled one (§9.3). In the supervising process the wait signals offers."
	<primitive: #futureException>
	^ self privateDeliverOffers exception
]

{ #category : #observing }
Future >> awaitOutcome [
	"Park while pending; then answer an Outcome describing the terminal outcome as data (§9.8):
	the result, the FailureDescription or the CancellationDescription, never signalling the
	producer's failure and never delivering its cancellation (F-34.3-107). Repeated observations
	answer fresh wrappers over the same payload (F-34.3-110). Forbidden in a transaction, even
	for a terminal producer (§9.8.5). In the supervising process the wait signals offers."
	<primitive: #futureAwaitOutcome>
	^ self privateDeliverOffers awaitOutcome
]

{ #category : #observing }
Future >> awaitOutcomeOrOffer [
	"Wait until my producer has settled or offers restarts, whichever is first, and answer the Outcome
	or the LiveOffer as data (§19.12.9): neither the producer's failure nor RestartOffered is
	signalled. For the process that supervises the producer alone; every other one gets
	OwnershipError, and so does everyone for a producer created without supervision."
	| offer |
	offer := self privateAwaitOffer: true.
	^ offer isNil
		ifTrue: [ self awaitOutcome ]
		ifFalse: [ offer ]
]

{ #category : #private }
Future >> privateDeliverOffers [
	"I am observed by the process that supervises my producer, before that has settled (§19.12.12;
	ADR-041 J.2): signal its offers here, one at a time, until it has."
	| var offer |
	[ (offer := self privateAwaitOffer: false) isNil ] whileFalse: [ offer privateDeliver ]
]

{ #category : #private }
Future >> privateAwaitOffer: aBoolean [
	"Wait for an offer of my producer or for its settlement and answer the LiveOffer or nil; with
	aBoolean also an offer that is being handled further down. OwnershipError for another process
	than the supervising one, and for a producer that nobody supervises."
	<primitive: #offerAwait>
	^ self primitiveFailed
]

{ #category : #controlling }
Future >> cancel [
	"An observation handle grants no cancellation authority (§8.11.1–8.11.2, §8.11.8;
	F-34.3-131): the request fails before inspecting anything. Cancellation belongs to the Task
	control handle or a CancellationCapability it issued."
	^ OwnershipError signal: 'a Future is an observation handle: it grants no cancellation authority'
]

{ #category : #controlling }
Future >> cancellation [
	"An observation handle cannot be upgraded into a cancellation capability (§8.11.5, §8.11.8;
	F-34.3-131)."
	^ OwnershipError signal: 'a Future is an observation handle: it issues no cancellation capability'
]

{ #category : #printing }
Future >> printOn: aStream [
	aStream nextPutAll: 'a Future('; nextPutAll: self state printString; nextPut: $)
]

{ #category : #copying }
Future >> deepCopyInto: copies [
	"A future is a protocol object: its own deep copy (D174 (3))."
	^ self
]

{ #category : #copying }
Future >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
