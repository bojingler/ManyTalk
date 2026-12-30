"I select what the handlers around a turn's code take (TesseraHome >> evaluate:answering:in:), class side only: every exception but a Warning or a Notification that goes on by itself. That one is left to ManyTalk, which runs its default action while the signal lasts, so that what the action signals finds the application's handlers, as it does outside a turn. One that a handler of the application has handed on, by pass or outer, is selected: its search began in that handler, and not where it was signalled."
Class {
	#name : #TesseraTurnSelector,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Homes'
}

{ #category : #testing }
TesseraTurnSelector class >> goesOn: anException [
	"Whether a turn goes on with anException's default action, as it does outside a transaction: a Warning or a Notification that can be resumed, also one that a handler passed on. Told by its class, which may override class."
	^ ((TesseraValues is: anException kindOf: Warning) or: [ TesseraValues is: anException kindOf: Notification ]) and: [ anException isResumable ]
]

{ #category : #testing }
TesseraTurnSelector class >> handles: anException [
	"Sent by the search for a handler: from the activation that signalled anException, or from the handler that handed it on."
	^ ((self goesOn: anException) and: [ anException signalContext == thisContext sender ]) not
]
