"Fixture of the re-signal's tests (§18.5): a resumable exception that overrides signal and handles its own
signal there, to hand it on with pass, or with outer if that is my text."
Class {
	#name : #ConformanceGuardedSignal,
	#superclass : #Exception,
	#escapeSchema : { #tag : #ConformanceGuardedSignal, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Transactions'
}

{ #category : #signalling }
ConformanceGuardedSignal >> signal [
	^ [ super signal ]
		on: ConformanceGuardedSignal
		do: [ :e | self messageText = 'outer' ifTrue: [ e outer ] ifFalse: [ e pass ] ]
]
