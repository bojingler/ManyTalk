"I am signalled by a read of a write-once or process-local binding made while the binding's own
initialization rule is being evaluated in the reading process (spec §4.9.4, §6.4): by the rule
itself, by a rule it reads that reads it back, or, for a write-once binding, by a structured child
of the rule. The rule is not evaluated again. A rule that handles me may complete and its result is
stored; otherwise it fails, nothing is stored and the outer read receives me."
Class {
	#name : #RecursiveInitialization,
	#superclass : #UnboundBinding,
	#escapeSchema : { #tag : #RecursiveInitialization, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
