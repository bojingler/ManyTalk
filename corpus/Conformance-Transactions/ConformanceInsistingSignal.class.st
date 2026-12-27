"Fixture of the re-signal's tests (§5.5.5, §18.5): an exception whose own signal has a handler. That one passes me on
until I have left a transaction. Then it signals me again in a task scope, whose body fails, and a cleanup block of the
body runs. With the text 'passes' the handler passes me there. With any other it signals me anew, goes on after the
scope and takes me, with #taken."
Class {
	#name : #ConformanceInsistingSignal,
	#superclass : #Exception,
	#escapeSchema : { #tag : #ConformanceInsistingSignal, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Transactions'
}

{ #category : #signalling }
ConformanceInsistingSignal >> signal [
	^ [ super signal ]
		on: ConformanceInsistingSignal
		do: [ :e |
			e isResumable ifTrue: [ e pass ].
			[ TaskScope run: [ :scope |
				[ super signal ]
					on: ConformanceInsistingSignal
					do: [ :again |
						[ KeyNotFound signal ]
							ensure: [ self messageText = 'passes' ifTrue: [ e pass ] ifFalse: [ super signal ] ] ] ] ]
				on: ScopeFailure
				do: [ :failure | failure return: nil ].
			e return: #taken ]
]

{ #category : #'handler control' }
ConformanceInsistingSignal >> defaultAction [
	^ #late
]
