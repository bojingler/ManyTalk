"An inbox of the MCP endpoint's tests, each of whose lines is there from the moment on that its condition holds: what a client sends while the endpoint waits for a work."
Class {
	#name : #McpScriptedInbox,
	#superclass : #IdentityObject,
	#instVars : [ 'lines', 'words', 'ending' ],
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpScriptedInbox class >> new [
	^ self basicNew setLines
]

{ #category : #initialization }
McpScriptedInbox >> setLines [
	lines := OrderedCollection new.
	words := OrderedCollection new
]

{ #category : #scripting }
McpScriptedInbox >> line: aString when: aBlock [
	"aString comes after the lines before it, once aBlock answers true."
	lines addLast: { aString. aBlock }
]

{ #category : #scripting }
McpScriptedInbox >> ending: aBlock [
	"aBlock is asked after the end, whenever the endpoint asks whether it is to stop at once; without one the answer is false."
	ending := aBlock
]

{ #category : #inbox }
McpScriptedInbox >> stopsAtOnce [
	^ ending notNil and: [ ending value ]
]

{ #category : #inbox }
McpScriptedInbox >> isEmpty [
	^ lines isEmpty or: [ ((lines first at: 2) value) not ]
]

{ #category : #inbox }
McpScriptedInbox >> looksEmpty [
	^ self isEmpty
]

{ #category : #inbox }
McpScriptedInbox >> next [
	^ lines removeFirst at: 1
]

{ #category : #inbox }
McpScriptedInbox >> owes: anInteger [
	"The endpoint's word on the messages that it has taken and not done, kept where it says something new."
	(words isEmpty or: [ words last ~= anInteger ]) ifTrue: [ words addLast: anInteger ]
]

{ #category : #inbox }
McpScriptedInbox >> words [
	^ words asArray
]

{ #category : #inbox }
McpScriptedInbox >> watchPuts [
]

{ #category : #inbox }
McpScriptedInbox >> unwatchPuts [
]
