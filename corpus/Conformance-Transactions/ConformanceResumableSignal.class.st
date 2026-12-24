"Fixture of the answers to a transaction's #resume (§19.12.2, §18.5): an exception that can be resumed and
whose escape schema declares what with, so that #resume is on offer."
Class {
	#name : #ConformanceResumableSignal,
	#superclass : #Exception,
	#escapeSchema : { #tag : #ConformanceResumableSignal, #delivery : #typed, #resumption : #completedValue, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Transactions'
}
