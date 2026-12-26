"Fixture of ConformanceHandlerSearchTest: an exception that can leave a transaction (§18.2) and whose default
action signals a Notification."
Class {
	#name : #ConformanceSignallingException,
	#superclass : #Exception,
	#escapeSchema : { #tag : #ConformanceSignallingException, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Execution'
}

{ #category : #'handler control' }
ConformanceSignallingException >> defaultAction [
	^ Notification signal: 'the default action'
]
