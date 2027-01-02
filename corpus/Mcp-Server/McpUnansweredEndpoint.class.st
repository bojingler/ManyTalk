"An endpoint for McpEndpointTest that gets no answer from those it is told (silent:), by the names under which it asks them (McpEndpoint >> asking:do:ifFailed:): each such question fails with 'out of order'. A journal that is none (journalStatus:intents:) lets a test see when a unit would close."
Class {
	#name : #McpUnansweredEndpoint,
	#superclass : #McpEndpoint,
	#instVars : [ 'silent', 'status' ],
	#category : 'Mcp-Server'
}

{ #category : #accessing }
McpUnansweredEndpoint >> silent: someNames [
	silent := someNames
]

{ #category : #asking }
McpUnansweredEndpoint >> asking: aString do: aBlock ifFailed: anotherBlock [
	(silent notNil and: [ silent includes: aString ]) ifFalse: [ ^ super asking: aString do: aBlock ifFailed: anotherBlock ].
	^ super asking: aString do: [ self error: 'out of order' ] ifFailed: anotherBlock
]

{ #category : #journal }
McpUnansweredEndpoint >> journalStatus: anArrayOrNil intents: someIntents [
	"As if I kept a journal whose recorder answers anArrayOrNil, with someIntents to close the unit; nil for both ends it."
	status := anArrayOrNil.
	journal := someIntents ifNotNil: [ :each | #none ].
	intents := (someIntents ifNil: [ #() ]) asOrderedCollection
]

{ #category : #journal }
McpUnansweredEndpoint >> journalStatus [
	^ status ifNil: [ super journalStatus ]
]

{ #category : #journal }
McpUnansweredEndpoint >> intents [
	^ intents
]

{ #category : #journal }
McpUnansweredEndpoint >> journalNote [
	^ journalNote
]
