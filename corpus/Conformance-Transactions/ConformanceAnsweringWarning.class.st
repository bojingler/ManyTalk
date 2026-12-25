"Fixture of the re-signal's tests (§18.1): a Warning whose default action answers #default, so that a
handler that signals it again can show the value that it went on with. It has a schema of its own and
arrives beyond a boundary as itself."
Class {
	#name : #ConformanceAnsweringWarning,
	#superclass : #Warning,
	#escapeSchema : { #tag : #ConformanceAnsweringWarning, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Transactions'
}

{ #category : #'handler control' }
ConformanceAnsweringWarning >> defaultAction [
	^ #default
]
