"The connection of the MCP endpoint's own ToolSession (ADR-035 C.4, E.1; slice WS-MC1a), the session that answers the code tools and the diagnostics and evaluates nothing: it runs in the endpoint's process, handleText: answers each request at once, and I keep the texts it sends — its reply — for the endpoint to take (take), as ToolEvaluator keeps its turn's reply. The session never reads from me: it is driven request by request, never run."
Class {
	#name : #McpReplyCapture,
	#superclass : #IdentityObject,
	#instVars : [ 'sent' ],
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpReplyCapture class >> new [
	^ self basicNew setSent
]

{ #category : #initialization }
McpReplyCapture >> setSent [
	sent := OrderedCollection new
]

{ #category : #sending }
McpReplyCapture >> sendText: aString [
	sent add: aString
]

{ #category : #accessing }
McpReplyCapture >> take [
	"The texts sent since the last take, oldest first, and forget them."
	| taken |
	taken := sent asArray.
	sent := OrderedCollection new.
	^ taken
]

{ #category : #receiving }
McpReplyCapture >> hasInput: milliseconds [
	^ false
]

{ #category : #receiving }
McpReplyCapture >> receiveMessage [
	^ nil
]

{ #category : #lifecycle }
McpReplyCapture >> close [
]

{ #category : #testing }
McpReplyCapture >> isOpen [
	^ true
]
