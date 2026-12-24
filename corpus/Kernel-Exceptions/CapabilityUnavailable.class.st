"I am signalled by an operation of an optional capability that this implementation does not provide
(the specification's 'Conformance'), before the operation has any effect: Transaction atomicWaiting:
(§16.9.1) evaluates nothing of its block. A program can so tell a missing capability from a mistake
of its own, a misspelt selector (MessageNotUnderstood) or an operation refused where it stands
(TransactionEffectError). StagedConformance current leftOut names what is not provided.

The specification asks for the refusal and leaves its error open: §4.11.4 lists no category for it.
The category is ManyTalk's own until the specification names one."
Class {
	#name : #CapabilityUnavailable,
	#superclass : #Error,
	#escapeSchema : { #tag : #CapabilityUnavailable, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
