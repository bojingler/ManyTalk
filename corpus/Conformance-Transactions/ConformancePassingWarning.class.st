"Fixture of the answer plans' tests (§19.12.4): a Warning whose default action hands it on with pass."
Class {
	#name : #ConformancePassingWarning,
	#superclass : #Warning,
	#escapeSchema : { #tag : #ConformancePassingWarning, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Transactions'
}

{ #category : #'handler control' }
ConformancePassingWarning >> defaultAction [
	^ self pass
]
