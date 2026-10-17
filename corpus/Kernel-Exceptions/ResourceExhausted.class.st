"The resource failure of the implementation's declared resource protocol (spec §4.11.4, §2.6, §27.6): an allocation, object-ID reservation or ledger admission could not be satisfied. Reporting me never needs allocation (§27.6.4)."
Class {
	#name : #ResourceExhausted,
	#superclass : #Error,
	#escapeSchema : { #tag : #ResourceExhausted, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
