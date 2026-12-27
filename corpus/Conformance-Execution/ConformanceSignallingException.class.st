"Fixture of ConformanceHandlerSearchTest: an exception that can leave a transaction (§18.2) and whose default
action signals a Notification; an Error where the message text is 'error', and where it is 'handled' an Error that
the action handles itself."
Class {
	#name : #ConformanceSignallingException,
	#superclass : #Exception,
	#escapeSchema : { #tag : #ConformanceSignallingException, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Execution'
}

{ #category : #'handler control' }
ConformanceSignallingException >> defaultAction [
	self messageText = 'error' ifTrue: [ ^ KeyNotFound signal: 'the default action' ].
	self messageText = 'handled' ifTrue: [
		^ [ KeyNotFound signal: 'the default action' ] on: KeyNotFound do: [ :e | e return: #own ] ].
	^ Notification signal: 'the default action'
]
