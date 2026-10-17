"I am the distinguishable construction failure of a safe callable (spec §6.9.9): an invalid or missing capture policy for a mutable cell, an inadmissible captured value (a source closure, borrowed binding, lease, capability or context, or process-owned mutable storage), an arity problem or a lexical non-local return in the block (§6.9.6). No handle is established."
Class {
	#name : #InvalidCapture,
	#superclass : #Error,
	#escapeSchema : { #tag : #InvalidCapture, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
