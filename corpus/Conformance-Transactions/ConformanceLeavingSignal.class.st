"Fixture of ConformanceCrossedDefaultActionTest (§18.2): an exception whose default action signals a Notification, and
whose own signal has a handler for that. The words of my text say what the handler does: 'returns' completes with
#taken, 'restarts' chooses a restart whose block answers #taken, and otherwise the action goes on and returns. With
'passes' the handler has taken me first and passed me, and the restart lies in its block."
Class {
	#name : #ConformanceLeavingSignal,
	#superclass : #Exception,
	#escapeSchema : { #tag : #ConformanceLeavingSignal, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Transactions'
}

{ #category : #testing }
ConformanceLeavingSignal >> says: aWord [
	^ self messageText includesSubstring: aWord
]

{ #category : #signalling }
ConformanceLeavingSignal >> signal [
	^ [ [ super signal. #late ] withRestart: #leave do: [ #taken ] ]
		on: Notification , ((self says: 'passes') ifTrue: [ ConformanceLeavingSignal ] ifFalse: [ KeyNotFound ])
		do: [ :e |
			(e isKindOf: Notification)
				ifTrue: [
					(self says: 'returns') ifTrue: [ e return: #taken ].
					(self says: 'restarts') ifTrue: [ e invokeRestart: #leave ].
					e resume: nil ]
				ifFalse: [
					[ e pass ] withRestart: #leave do: [ nil ].
					e return: #taken ] ]
]

{ #category : #'handler control' }
ConformanceLeavingSignal >> defaultAction [
	Notification signal: 'the default action'.
	^ #late
]
