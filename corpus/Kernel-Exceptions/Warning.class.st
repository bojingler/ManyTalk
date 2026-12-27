"I am a resumable exception that reports a condition the user may want to know about but that
does not prevent continuing: unhandled, I print my message on the Transcript and resume with nil.
The Transcript's own objects are made in the default allocation domain, so I print whatever region
the signalling code has selected, sealed, lent or handed over (§4.12.2).

Inside a transaction (spec §18.1; ADR-019 L.1, H.4): when no handler
within the transaction accepts me, I do not cross its abort boundary — my search ends there, my
default action runs at the signal point inside the transaction, signal answers nil and the
transaction goes on; no handler, predicate or ensure: block outside runs. My text goes to the
Transcript, which defers inside a transaction to its commit, so it appears when the transaction
commits and never when it aborts or for an attempt a retry discards. A handler within the
transaction may forward me with pass or outer: then I cross, aborting the transaction, and
a handler outside receives a fresh Warning with my messageText (my typed escape schema), which
cannot be resumed (TransactionBoundaryError). Unhandled outside, that Warning prints, and then atomic:
signals TransactionFailure with it as the cause (§18.2). signal forwards nothing: a handler that
signals me again, or signals a new Warning, runs the default action there and goes on. A subclass declares its own escape schema to reach
handlers of its class across the boundary: schemas are not inherited (§19.11.2), and a forwarded
subclass without one crosses as a TransactionFailure, which ends the process where nobody takes it."
Class {
	#name : #Warning,
	#superclass : #Exception,
	#escapeSchema : { #tag : #Warning, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #'handler control' }
Warning >> defaultAction [
	"Under the default allocation domain: what printing makes is the runtime's, and the domain the
	signalling code selected may refuse it (§4.12.2, §4.14.5)."
	AllocationDomain
		select: nil
		during: [ Transcript show: 'Warning: '; show: self messageText; cr ].
	^ nil
]
