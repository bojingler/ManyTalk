"I am a resumable exception that means nothing when unhandled: defaultAction answers nil, so an
unhandled Notification signal simply evaluates to nil.

Inside a transaction (spec §18.1; ADR-019 L.1): when no handler within
the transaction accepts me, I do not cross its abort boundary — my search ends there, my default
action runs at the signal point inside the transaction, signal answers nil and the transaction
goes on; no handler, predicate or ensure: block outside runs. A handler within the transaction
may forward me with pass or outer: then I cross, aborting the transaction, and a handler
outside receives a fresh Notification with my messageText (my typed escape schema), which cannot
be resumed (TransactionBoundaryError). Unhandled outside, it still has its default action, and then
atomic: signals TransactionFailure with it as the cause (§18.2). signal forwards nothing: a handler
that signals me again, or signals a new Notification, gets nil and goes on. A subclass declares its
own escape schema to reach handlers of its class across the boundary: schemas are not inherited
(§19.11.2), and a forwarded subclass without one crosses as a TransactionFailure whose origin is
#nonError, which ends the process where nobody takes it."
Class {
	#name : #Notification,
	#superclass : #Exception,
	#escapeSchema : { #tag : #Notification, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #'handler control' }
Notification >> defaultAction [
	^ nil
]
