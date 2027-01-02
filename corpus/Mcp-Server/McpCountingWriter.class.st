"A sources writer for McpEndpointTest that counts its work with many files: the texts that it gets from the host, the files that it lists as differing, and how often it is asked for all that happened on disk."
Class {
	#name : #McpCountingWriter,
	#superclass : #SourcesWriterBeside,
	#instVars : [ 'texts', 'listed', 'events', 'fails', 'polls' ],
	#category : 'Mcp-Server'
}

{ #category : #'disk changes' }
McpCountingWriter >> answerTo: somePathsOrNil texts: aBoolean [
	| answer |
	answer := super answerTo: somePathsOrNil texts: aBoolean.
	texts := self texts + ((answer at: 'files') count: [ :each | each includesKey: 'disk' ]).
	^ answer
]

{ #category : #requests }
McpCountingWriter >> divergedFiles [
	| files |
	files := super divergedFiles.
	listed := self listed + files size.
	^ files
]

{ #category : #requests }
McpCountingWriter >> poll [
	polls := self polls + 1.
	^ super poll
]

{ #category : #accessing }
McpCountingWriter >> polls [
	"How often I asked the host for every file that differs."
	^ polls ifNil: [ 0 ]
]

{ #category : #requests }
McpCountingWriter >> filesOnDisk [
	fails == true ifTrue: [ ^ self error: 'out of order' ].
	events := self events + 1.
	^ super filesOnDisk
]

{ #category : #accessing }
McpCountingWriter >> events [
	^ events ifNil: [ 0 ]
]

{ #category : #accessing }
McpCountingWriter >> fails: aBoolean [
	"Whether I can't say what happened on disk."
	fails := aBoolean
]

{ #category : #accessing }
McpCountingWriter >> texts [
	^ texts ifNil: [ 0 ]
]

{ #category : #accessing }
McpCountingWriter >> listed [
	^ listed ifNil: [ 0 ]
]
