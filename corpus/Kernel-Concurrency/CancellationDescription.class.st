"I describe the cancellation that ended an independent child (spec §8.5, §8.8; ADR-011 C.2):
the reason value the request carried (or nil) and the origin code of the request. I am the
payload of a cancelled Outcome and of a cancelled TransferReceiver, a read-only identity object
(tag VALUE) created by the runtime (mt_core::layout::cancellation_description) that passes every
boundary. Reading me is not cancellation: the outcome-mediated delivery of §8.8 happens only
through value, join and claim. The accessors arrive with the M2 corpus stream."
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
