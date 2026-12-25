"Fixture of ConformanceScopePlanTest (§19.12.4): a Warning whose default action ends the process, as an Error's does."
Class {
	#name : #ConformanceEndingWarning,
	#superclass : #Warning,
	#escapeSchema : { #tag : #ConformanceEndingWarning, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Structured'
}

{ #category : #'handler control' }
ConformanceEndingWarning >> defaultAction [
	<primitive: #unhandledException>
	self primitiveFailed
]
