"I am signalled by a context (spec §28.1) for what a context never does, and for a read of an activation that has ended. A context is a view of one
activation of its own process. It shows the receiver, the variables, the sender and the home while the activation runs, and nothing of them afterwards.
It changes no variable, and control never goes where it points: no return, no restart, no second run, no copy.

To leave an activation early use ^ in a block of its method, complete a handler (return:), or invoke a restart. To keep a value, keep the value and not
the context. Nothing has happened when I am signalled. Of another process's context every question but for what it is signals OwnershipError instead."
Class {
	#name : #InvalidContextOperation,
	#superclass : #Error,
	#escapeSchema : { #tag : #InvalidContextOperation, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
