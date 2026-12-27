"Fixture of the re-signal's tests (§18.5): a resumable exception that overrides signal and handles its own
signal there, to hand it on with pass, or with outer if that is my text. With the text 'taken outside' it takes
one that has left its transaction, and answers #taken."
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
		do: [ :e |
			(self messageText = 'taken outside' and: [ Transaction isActive not ]) ifTrue: [ e return: #taken ].
			self messageText = 'outer' ifTrue: [ e outer ] ifFalse: [ e pass ] ]
]
