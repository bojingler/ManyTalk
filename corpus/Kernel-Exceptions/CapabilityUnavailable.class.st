"I am signalled by an operation of an optional capability that this implementation does not provide
(the specification's 'Conformance'), before the operation has any effect: Transaction atomicWaiting:
(§16.9.1) evaluates nothing of its block, and Object >> whenUnreachableDo: (§28.4) registers no
finalizer. A program can so tell a missing capability from a mistake
of its own, a misspelt selector (MessageNotUnderstood) or an operation refused where it stands
(TransactionEffectError). StagedConformance current leftOut names what is not provided.

The category is one of §4.11.4's. Where the operation would be forbidden in the current transaction as
well, I am signalled in place of TransactionEffectError."
Class {
	#name : #CapabilityUnavailable,
	#superclass : #Error,
	#escapeSchema : { #tag : #CapabilityUnavailable, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
