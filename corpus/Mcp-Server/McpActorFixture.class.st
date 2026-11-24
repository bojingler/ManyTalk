"The behaviour of an actor an evaluation in McpEndpointTest spawns (slice WS-MV3b; ADR-035 K.4 item 6): my init turn notes the change journal's writer it ran under (initWriter), and every later turn answers the writer of its own process (writer) or installs a method on McpEndpointFixture (install:), answering nil or the text of the CodeChangeConflict that refused it — so that the test sees an actor spawned by a workspace's evaluation carry the evaluation's writer into all its turns, and its installs checked as the evaluation's are; since the slice's review a future a turn starts (futureWriter, futureInstall:) inherits it, and a later declaration of my environment is refused (redeclare); since its second review an init turn's declaration of another writer than its spawner's is refused (newActorBehaviour: #claimTools). Actor-owned state: the one string my init turn read."
Class {
	#name : #McpActorFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'initWriter' ],
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpActorFixture class >> newActorBehaviour: anArgumentOrNil [
	"The init turn: a behaviour that remembers the writer the init turn ran under — or, given #claimTools, what became of the init turn's declaration of the tools as the actor's writer: #refused, since the spawner had another (the second review of slice WS-MV3b)."
	anArgumentOrNil == #claimTools ifTrue: [
		^ self basicNew setInitWriter: ([ Actor declareEnvironment: { { ChangeJournal classVarNamed: 'Writer'. 'tools' } }. #declared ]
			on: InvalidArgument
			do: [ :error | error return: #refused ]) ].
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
	^ self class installSource: aSource
]

{ #category : #turns }
McpActorFixture class >> installSource: aSource [
	"Install aSource on McpEndpointFixture's instance side in the calling process: nil, or the text of the CodeChangeConflict that refused it."
	^ [ McpEndpointFixture
			addSelector: (Parser parseMethod: aSource) selector
			withMethod: (Compiler compile: aSource in: McpEndpointFixture classified: nil).
		nil ]
		on: CodeChangeConflict
		do: [ :error | error return: error messageText asString ]
]

{ #category : #turns }
McpActorFixture >> futureWriter [
	"The writer a future this turn starts runs under (slice WS-MV3b, its review's m3)."
	^ [ ChangeJournal writer ] future value
]

{ #category : #turns }
McpActorFixture >> futureInstall: aSource [
	"installSource: in a future this turn starts (the block captures the class, never self): nil, or the refusal's text."
	^ [ McpActorFixture installSource: aSource ] future value
]

{ #category : #turns }
McpActorFixture >> redeclare [
	"Declare the actor's environment again, naming the tools as its writer: refused after the init turn (slice WS-MV3b, its review's m2); the refusal's tag."
	^ [ Actor declareEnvironment: { { ChangeJournal classVarNamed: 'Writer'. 'tools' } }. #declared ]
		on: InvalidArgument
		do: [ :error | error return: #refused ]
]
