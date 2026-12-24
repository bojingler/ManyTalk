"I am signalled in the executing process when a block attempts a non-local return whose home activation has already returned or belongs to another logical process (spec §5.4, §6.8.8). The return does not happen; it cancels nothing and chooses no result.
I am signalled too, at the send, by the completion of an exception that no active handler handles:
return:, retry, retryUsing:, resume:, outer, pass and resignalAs: sent to an exception that was never
signalled, whose handler has completed, or whose handler ended with a cancellation or a transaction's
abortive exit whose cleanup sends it (§5.5.6, §8.3, §18.4). No control is transferred."
Class {
	#name : #CannotReturn,
	#superclass : #Error,
	#escapeSchema : { #tag : #CannotReturn, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
