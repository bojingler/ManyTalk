"The in-image channel an MCP workspace's durable session serves instead of a WebSocket (ADR-035 C.4; slice WS-MC1a): the connection of the ToolSession that is the workspace's front process, built in that process over two SharedQueues the MCP endpoint created — the inbox, whose one producer is the endpoint and whose one consumer I am, carrying the tool protocol's request texts { id, op, args } and at the end an element that is no String (McpWorkspace endMark); and the outbox, whose one producer I am and whose one consumer is the endpoint, carrying every reply and push the session sends. I answer the connection protocol ToolSession serves (WebSocketConnection's, as RecordingConnection answers it for the tests): hasInput: parks this process for the poll slice when the inbox is empty, receiveMessage answers the next request as a text frame — nil at the end mark, after which I am closed —, sendText: puts a text on the outbox (waiting while it is full: the endpoint drains it every slice), close closes me. Only Strings and the end mark cross, as values."
Class {
	#name : #McpChannel,
	#superclass : #IdentityObject,
	#instVars : [ 'inbox', 'outbox', 'open' ],
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpChannel class >> inbox: anInboxReference outbox: anOutboxReference [
	"The channel over the SharedReferences of the two queues the endpoint made."
	^ self basicNew setInbox: (SharedQueue on: anInboxReference) outbox: (SharedQueue on: anOutboxReference)
]

{ #category : #initialization }
McpChannel >> setInbox: anInbox outbox: anOutbox [
	inbox := anInbox.
	outbox := anOutbox.
	open := true
]

{ #category : #receiving }
McpChannel >> hasInput: milliseconds [
	"Whether a request, or the end, is waiting: at once when the inbox holds one or I am closed, else after parking this process for milliseconds (a cancellation point, ADR-011 B.3)."
	(open not or: [ inbox notEmpty ]) ifTrue: [ ^ true ].
	SystemClock sleepMillis: milliseconds.
	^ inbox notEmpty
]

{ #category : #receiving }
McpChannel >> hasInput [
	"Whether a request, or the end, is waiting now (slice WS-K89): no park."
	^ open not or: [ inbox looksEmpty not ]
]

{ #category : #receiving }
McpChannel >> signalsInput [
	"Whether my session may wait for events instead of polling me (slice WS-K89; ToolSession >> waitsForEvents): every request the endpoint puts on my inbox signals the session's process once it watches it (watchInput)."
	^ true
]

{ #category : #receiving }
McpChannel >> watchInput [
	"Watch my inbox's puts from the active process — my session's (slice WS-K89)."
	inbox watchPuts
]

{ #category : #receiving }
McpChannel >> receiveMessage [
	"The next request as a text frame, or nil once the end mark is read or I am closed."
	| item |
	open ifFalse: [ ^ nil ].
	inbox isEmpty ifTrue: [ ^ nil ].
	item := inbox next.
	(item isKindOf: String) ifTrue: [ ^ WebSocketFrame text: item ].
	open := false.
	^ nil
]

{ #category : #sending }
McpChannel >> sendText: aString [
	"Put one reply or push on the outbox for the endpoint; NetError once I am closed, as a closed WebSocket answers."
	open ifFalse: [ ^ NetError signal: 'the workspace channel is closed' ].
	outbox nextPut: aString
]

{ #category : #lifecycle }
McpChannel >> close [
	open := false
]

{ #category : #testing }
McpChannel >> isOpen [
	^ open
]
