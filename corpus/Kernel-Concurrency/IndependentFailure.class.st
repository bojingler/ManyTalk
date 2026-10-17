"I am signalled when an independent child's failure is delivered as control without a typed
reconstruction (spec §9.5, §19.11.8; ADR-011 F.3): Future >> value, join and TransferReceiver >>
claim on a failed producer whose description is descriptive or minimal signal me, carrying the
FailureDescription — never an instance of the original exception class (F-34.3-182). Handlers
read the description (failureDescription), its tag and whether it is descriptive; the
producer's exception graph is not exported. I am an Error with my own escape schema: the
description is a read-only object admissible for repeated observation, so it survives a further
boundary as a surviving reference. M2 slice 1 provides failureDescription (until the trusted
encoder lands it holds the stand-in the runtime publishes: the failing exception's class, or a
SmallInteger minimal failure); tag and isDescriptive arrive with the M2 corpus stream (ADR-011
H.1)."
Class {
	#name : #IndependentFailure,
	#superclass : #Error,
	#instVars : [ 'failureDescription' ],
	#escapeSchema : { #tag : #IndependentFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #failureDescription : #survivingReference }, #causalLimit : 16 },
	#category : 'Kernel-Concurrency'
}

{ #category : #accessing }
IndependentFailure >> failureDescription [
	"The safe description of the producer's failure (a FailureDescription once the encoder
	lands; the runtime's stand-in until then)."
	^ failureDescription
]
