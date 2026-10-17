"I am the terminal outcome of an independent child as data (spec §9.8; ADR-011 C.2, C.5): a
fresh read-only identity object (tag VALUE) that awaitOutcome answers, holding the variant
(#succeeded, #failed or #cancelled) and the payload — the result, the FailureDescription (or the
SmallInteger-encoded minimal failure of §27.6.4) or the CancellationDescription. Observing me
never signals the producer's failure and never delivers its cancellation (§9.8.2, F-34.3-107);
repeated observations answer fresh wrappers over the same payload identity (§9.8.4,
F-34.3-110). I pass every boundary (a read-only object). My slots are filled by the runtime
(mt_core::layout::outcome_object, read by the outcomeVariant and outcomePayload primitives); the
derived protocol isSucceeded isFailed isCancelled result failureDescription
cancellationDescription arrives with the M2 corpus stream (ADR-011 H.1)."
Class {
	#name : #Outcome,
	#superclass : #IdentityObject,
	#instVars : [ 'variant', 'payload' ],
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
Outcome class >> new [
	"Outcomes are created by Future >> awaitOutcome (the futureAwaitOutcome primitive), never directly."
	^ self shouldNotImplement
]
