"I am signalled by a write that the access barrier rejects because the target is immutable: a slot of a completed value (an element of an array literal among them), an element of a read-only Array or another immutable-content identity object, unfinished construction storage addressed reflectively (spec §1.10), or an argument binding (§6.8.4)."
Class {
	#name : #ImmutableError,
	#superclass : #Error,
	#escapeSchema : { #tag : #ImmutableError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
