"I am the failed outcome of a TaskScope (spec §10.5, §10.8; ADR-018 E.5–E.6), delivered by join
or at the scope's exit: the child failures the scope recorded, the cancellation incorporated, and
— when the scope's body failed — that error as my cause, with only the child failures no join had
delivered yet (§10.8, F-34.3-075).

bodyFailure describes that error, as failures describe the children's. bodyFailure lapsedOffer says which
restarts the body had on offer (withRestart:offering:do:), and planChoosing: makes of it an AnswerPlan for
running the work again, with TaskScope run:answering: or in a new process; each of my failures has its own.
cause is the exception itself, which can be out of my process's reach: it may lie in storage that a cleanup
block has returned. A restart around the scope is still there: invokeRestart: through me chooses it.

Every delivery of one recorded outcome is a fresh
ScopeFailure over the identical failures Array, in the same order (§10.7, F-34.3-074), except when the
preallocated minimal failure stands in (row 7 of §27.6.10)."
Class {
	#name : #ScopeFailure,
	#superclass : #StructuredFailure,
	#category : 'Kernel-Structured'
}

{ #category : #accessing }
ScopeFailure >> bodyFailure [
	"The failure of the scope's body as a FailureDescription, with its lapsed offer; nil where the body has not failed,
	and where a program has given me another cause.
	The runtime makes it at the scope's exit where the body had made an offer, or where the exception lies outside my
	process's own storage. Any other is made here when it is asked for, and tells what the exception is by then; it has
	no offer, since there was none. nil also where the description was lost (isBodyFailureOmitted) and the process may
	not read the exception any more, and where there is no memory for the description now (§27.6.4)."
	| description |
	(bodyFailure isKindOf: FailureDescription) ifTrue: [ ^ bodyFailure ].
	(cause isNil or: [ bodyFailure == false ]) ifTrue: [ ^ nil ].
	description := [ FailureDescription of: cause ] on: InvalidArgument do: [ :e | e return: nil ].
	^ (description isKindOf: FailureDescription) ifTrue: [ description ] ifFalse: [ nil ]
]

{ #category : #testing }
ScopeFailure >> isBodyFailureOmitted [
	"Whether there was no memory at the scope's exit for the description of the body's failure (§27.6.4), so that
	an offer of the body may be missing from bodyFailure."
	^ bodyFailure == true
]
