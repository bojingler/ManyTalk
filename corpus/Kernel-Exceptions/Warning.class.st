"I am a resumable exception that reports a condition the user may want to know about but that
does not prevent continuing: unhandled, I print my message on the Transcript and resume with nil.

Inside a transaction (spec §18.1 as revised on 2026-10-20; ADR-019 L.1, H.4): when no handler
within the transaction accepts me, I do not cross its abort boundary — my search ends there, my
default action runs at the signal point inside the transaction, signal answers nil and the
transaction goes on; no handler, predicate or ensure: block outside runs. My text goes to the
Transcript, which defers inside a transaction to its commit, so it appears when the transaction
commits and never when it aborts or for an attempt a retry discards. A handler within the
transaction may forward me with pass, outer or signal: then I cross, aborting the transaction, and
a handler outside receives a fresh Warning with my messageText (my typed escape schema), which
cannot be resumed (TransactionBoundaryError); unhandled outside, that Warning prints and atomic:
answers nil. A new Warning signalled inside a handler block is not forwarded. A subclass declares
its own escape schema to reach handlers of its class across the boundary: schemas are not
inherited (§19.11.2), and a forwarded subclass without one crosses as a TransactionFailure, whose
default action answers nil."
Class {
	#name : #Warning,
	#superclass : #Exception,
	#escapeSchema : { #tag : #Warning, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #'handler control' }
Warning >> defaultAction [
	Transcript show: 'Warning: '; show: self messageText; cr.
	^ nil
]
