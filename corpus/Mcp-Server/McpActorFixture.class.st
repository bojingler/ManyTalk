"The behaviour of an actor an evaluation in McpEndpointTest spawns (slice WS-MV3b; ADR-035 K.4 item 6): my init turn notes the change journal's writer it ran under (initWriter), and every later turn answers the writer of its own process (writer) or installs a method on McpEndpointFixture (install:), answering nil or the text of the CodeChangeConflict that refused it — so that the test sees an actor spawned by a workspace's evaluation carry the evaluation's writer into all its turns, and its installs checked as the evaluation's are. Actor-owned state: the one string my init turn read."
Class {
	#name : #McpActorFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'initWriter' ],
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpActorFixture class >> newActorBehaviour: anArgumentOrNil [
	"The init turn: a behaviour that remembers the writer the init turn ran under."
	^ self basicNew setInitWriter: ChangeJournal writer
]

{ #category : #initialization }
McpActorFixture >> setInitWriter: aWriterOrNil [
	initWriter := aWriterOrNil
]

{ #category : #turns }
McpActorFixture >> initWriter [
	"The writer my init turn ran under."
	^ initWriter
]

{ #category : #turns }
McpActorFixture >> writer [
	"The writer this turn runs under."
	^ ChangeJournal writer
]

{ #category : #turns }
McpActorFixture >> install: aSource [
	"Install aSource on McpEndpointFixture's instance side in this turn: nil, or the refusal's text."
	^ [ McpEndpointFixture
			addSelector: (Parser parseMethod: aSource) selector
			withMethod: (Compiler compile: aSource in: McpEndpointFixture classified: nil).
		nil ]
		on: CodeChangeConflict
		do: [ :error | error return: error messageText asString ]
]
