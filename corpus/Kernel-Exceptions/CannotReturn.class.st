"I am signalled in the executing process when a block attempts a non-local return whose home activation has already returned or belongs to another logical process (spec §5.4, §6.8.8). The return does not happen; it cancels nothing and chooses no result."
Class {
	#name : #CannotReturn,
	#superclass : #Error,
	#escapeSchema : { #tag : #CannotReturn, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
