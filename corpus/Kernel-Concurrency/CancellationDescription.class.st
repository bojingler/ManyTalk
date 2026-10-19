"I describe the cancellation that ended an independent child (spec §8.5, §8.8, §9.8.2; ADR-011
C.2): the reason value the request carried (nil in M2, whose requests carry no payload) and
the origin code of the cancelled process. I am the payload of a cancelled Outcome and the
RESULT of a cancelled TransferReceiver, a read-only identity object (tag VALUE) created by the
runtime at settlement with AllocationClass Reporting (mt_core::layout::cancellation_description);
when that allocation fails, settlement leaves the minimal record of §27.6.4 in the handle and the
first observation materialises me from it. I pass every boundary. Reading me is not
cancellation and grants no cancellation authority (§9.8.2): value, join and claim signal
ProducerCancelled carrying me (§9.3, §4.19.3 as revised on 2026-10-19), an ordinary failure of
the observer, never its cancellation."
Class {
	#name : #CancellationDescription,
	#superclass : #IdentityObject,
	#instVars : [ 'reason', 'origin' ],
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
CancellationDescription class >> new [
	"Descriptions are produced by the runtime at settlement, never created directly."
	^ self shouldNotImplement
]

{ #category : #accessing }
CancellationDescription >> reason [
	"The reason value the cancellation request carried, or nil."
	^ reason
]

{ #category : #accessing }
CancellationDescription >> origin [
	"The origin code of the cancelled activity (an Integer; never a worker identity)."
	^ origin
]

{ #category : #printing }
CancellationDescription >> printOn: aStream [
	aStream nextPutAll: 'a CancellationDescription'.
	reason ifNotNil: [ :r | aStream nextPut: $(; print: r; nextPut: $) ]
]
