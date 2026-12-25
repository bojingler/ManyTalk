"I am signalled in the executing process when control is asked to go to an activation that is not
there: by a block's non-local return whose home activation has already returned or belongs to
another logical process (spec §5.4, §6.8.8), as for every ^ in the block of a future, a task, a fork
or a parallel callback and in the blocks made in it, whose home is the method that wrote them; by
the evaluation of another process's block that contains such a return, before its body begins
(§6.8.11); and by return:, retry, retryUsing:, resume:, resignalAs:, outer, pass and isNested sent
to an exception that no active handler handles (§5.5.6): one that was never signalled, whose handler
has completed, whose default action runs, or whose handler ended with a cancellation or a
transaction's abortive exit whose cleanup sends it (§8.3, §18.4). While the default action runs the
signal is active: resume: and the messages about restarts work there, and signal me in the other
cases. The transfer does not happen; it cancels nothing and chooses no result."
Class {
	#name : #CannotReturn,
	#superclass : #Error,
	#escapeSchema : { #tag : #CannotReturn, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
