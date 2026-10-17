"I am the observation handle of an independent child (spec §8.11.3, §9; ADR-011 C.2, C.5): a
runtime-protected object whose slots — the pending child's ledger index, the state (#pending
#completed #failed #cancelled), the terminal outcome and the handle kind (#future or #task) —
are reached only by the future* primitives (mt_core::layout::future_object). While the child is
pending, its record in the admission ledger carries the obligation; settlement copies the
terminal outcome into me and frees the record, so a settled future needs no record (§27.6.8).

Observation is repeatable (§9.3): value, join and result answer the result or re-deliver the
failure (a typed reconstruction or IndependentFailure, §9.5) or the cancellation (§8.8) every
time; exception answers the failure without delivering it; awaitOutcome answers an Outcome as
data and never signals (§9.8). I grant nothing beyond observation — there is no path from me to
a Task or a CancellationCapability (§8.11.5, F-34.3-131) — and I pass every boundary as a
repeatedly shareable protocol object (ADR-011 C.5). Creation is the childCreate primitive
behind BlockClosure >> future and futureSnapshotting: (futureTransferTo: and
futureSnapshotting:transferTo: arrive with the transfer slice).

M2 slice 1 provides state, isPending, isCompleted, isFailed, isCancelled, value, join and
result; exception and awaitOutcome arrive with the M2 corpus stream (ADR-011 H.1). Until the
trusted encoder lands, a failed future's outcome stands in for the FailureDescription: the
failing exception's class (or a SmallInteger minimal failure, §27.6.4), which IndependentFailure
carries as its failureDescription."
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
	"Park while pending; then answer the result, signal IndependentFailure carrying the
	failure, or deliver the producer's cancellation to the observer (§8.8). Repeatable (§9.3)."
	<primitive: #futureValue>
	self primitiveFailed
]

{ #category : #observing }
Future >> join [
	^ self value
]

{ #category : #observing }
Future >> result [
	^ self value
]

{ #category : #printing }
Future >> printOn: aStream [
	aStream nextPutAll: 'a Future('; nextPutAll: self state printString; nextPut: $)
]
