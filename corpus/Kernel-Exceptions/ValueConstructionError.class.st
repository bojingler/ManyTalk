"I am signalled by value completion (spec §1.9) when the construction storage cannot become a valid value: an uninitialised required field, an unfinished component, a direct value-to-value cycle, an inadmissible embedded reference, or a violated declared constraint. No partially completed value becomes visible."
Class {
	#name : #ValueConstructionError,
	#superclass : #Error,
	#escapeSchema : { #tag : #ValueConstructionError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
