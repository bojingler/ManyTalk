"I am signalled when a pending offer is answered with a restart that it does not list, or with
arguments that do not satisfy the restart's declaration (spec §19.12.5, §19.12.9). The offer stays
pending, and the process that waits for its answer is not affected."
Class {
	#name : #InvalidAnswer,
	#superclass : #Error,
	#escapeSchema : { #tag : #InvalidAnswer, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
