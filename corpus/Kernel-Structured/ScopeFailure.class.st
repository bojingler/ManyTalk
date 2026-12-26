"I am the failed outcome of a TaskScope (spec §10.5, §10.8; ADR-018 E.5–E.6), delivered by join
or at the scope's exit: the child failures the scope recorded, the cancellation incorporated, and
— when the scope's body failed — that error as my cause, with only the child failures no join had
delivered yet (§10.8, F-34.3-075). cause lapsedOffer says which restarts the body had on offer
(withRestart:offering:do:), and planChoosing: makes of it an AnswerPlan for running the work again, with
TaskScope run:answering: or in a new process; each of my failures has its own. A restart around the scope
is still there: invokeRestart: through me chooses it. Every delivery of one recorded outcome is a fresh
ScopeFailure over the identical failures Array, in the same order (§10.7, F-34.3-074), except when the
preallocated minimal failure stands in (row 7 of §27.6.10)."
Class {
	#name : #ScopeFailure,
	#superclass : #StructuredFailure,
	#category : 'Kernel-Structured'
}
