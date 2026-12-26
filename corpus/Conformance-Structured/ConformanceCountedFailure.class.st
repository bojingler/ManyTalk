"Fixture of ConformanceOfferEndingTest: an Error whose default action first says that it runs, #default in
the log that I was given and #defaultRan as a checkpoint, and then ends the process as any Error's does.
Without a log it answers #default and ends nothing: a transaction, where it must not run at all, could not
end a process, and a test there would go round without end. I have an escape schema, so that I cross a
boundary as myself, without the log."
Class {
	#name : #ConformanceCountedFailure,
	#superclass : #Error,
	#instVars : [ 'log' ],
	#escapeSchema : { #tag : #ConformanceCountedFailure, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil, #log : nil } },
	#category : 'Conformance-Structured'
}

{ #category : #'instance creation' }
ConformanceCountedFailure class >> log: aLog [
	"aLog is a log of ConformanceStructuredCase, or nil for the checkpoint alone."
	^ self new setLog: aLog
]

{ #category : #private }
ConformanceCountedFailure >> setLog: aLog [
	log := aLog
]

{ #category : #'handler control' }
ConformanceCountedFailure >> defaultAction [
	Checkpoint reach: #defaultRan.
	log isNil ifTrue: [ ^ #default ].
	ConformanceStructuredCase logEntry: #default in: log.
	^ super defaultAction
]
