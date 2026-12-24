"I am signalled by a read of a write-once binding that is unbound and declares no initialization
rule (spec §4.9.4): unbound is a state, not a value, so the read answers nothing and stores
nothing. Store a value first — nil is one —, or ask isBound. Inside a transaction I am an exception
of the attempt like any other: if the binding is bound before the transaction publishes, it runs
again and reads the value."
Class {
	#name : #UnboundBinding,
	#superclass : #Error,
	#escapeSchema : { #tag : #UnboundBinding, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
