"A stand-in for the MCP endpoint's carrier in the tests (ADR-035 C.1, I; slice WS-MC1a): it records every message the endpoint sends — { text. exchange } — and the transcript pieces it echoes, as WS-MC1b's stdio carrier puts them on standard output and standard error and WS-MC3's HTTP carrier on the response of its exchange. The endpoint is transport-free: what it asks of a carrier is send:exchange: and, optionally, transcript:."
Class {
	#name : #McpRecordingTransport,
	#superclass : #IdentityObject,
	#instVars : [ 'sent', 'parsed', 'echoed' ],
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpRecordingTransport class >> new [
	^ self basicNew setSent
]

{ #category : #initialization }
McpRecordingTransport >> setSent [
	sent := OrderedCollection new.
	parsed := OrderedCollection new.
	echoed := OrderedCollection new
]

{ #category : #carrying }
McpRecordingTransport >> send: aText exchange: anExchangeOrNil [
	"One outgoing message, a JSON-RPC response or notification without an embedded newline."
	sent add: { aText. anExchangeOrNil }.
	parsed add: (Json parse: aText)
]

{ #category : #carrying }
McpRecordingTransport >> transcript: aString [
	"A piece of Transcript output, which the stdio carrier puts on standard error."
	echoed add: aString
]

{ #category : #accessing }
McpRecordingTransport >> sent [
	"The texts sent, oldest first."
	^ (sent collect: [ :each | each at: 1 ]) asArray
]

{ #category : #accessing }
McpRecordingTransport >> sentObjects [
	"The messages sent, parsed (once, as they were sent)."
	^ parsed asArray
]

{ #category : #accessing }
McpRecordingTransport >> exchanges [
	"The exchanges the messages were sent for, oldest first."
	^ (sent collect: [ :each | each at: 2 ]) asArray
]

{ #category : #accessing }
McpRecordingTransport >> echoed [
	^ echoed asArray
]

{ #category : #accessing }
McpRecordingTransport >> responseTo: anId [
	"The response to the request anId (the first), parsed, or nil."
	^ parsed detect: [ :each | (each includesKey: 'id') and: [ (each at: 'id') = anId ] ] ifNone: [ nil ]
]

{ #category : #accessing }
McpRecordingTransport >> notifications: aMethod [
	"The notifications named aMethod sent, parsed, oldest first."
	^ (self sentObjects select: [ :each | (each at: 'method' ifAbsent: [ nil ]) = aMethod ]) asArray
]
