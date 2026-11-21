"What crosses between a connection task serving /mcp and the endpoint's carrier under manytalk serve --mcp (ADR-035 C.5; slice WS-MC3), through two kinds of SharedQueue: the endpoint's inbox (many producers, the connection tasks and the listener; one consumer, McpHttp) and each exchange's reply queue (one producer, McpHttp; one consumer, the exchange's connection task, McpHttpExchange). So I am a value, every field a value or a shared reference: kind, a Symbol; exchange, the exchange's id (16 hex digits of operating-system entropy the connection task drew); text, a JSON-RPC message or a session id; session, a legacy session's Mcp-Session-Id or nil; reply, the SharedReference of the exchange's reply queue; modern, whether the message speaks the modern revision.

On the inbox: #request, #notification and #initialize carry a message, its exchange, its session and its reply queue; #cancel says that the client closed a modern request's response stream (its cancellation, C.5); #gone that a legacy client went away (no cancellation: its revision says a disconnect is none); #delete ends a legacy session (HTTP DELETE); #end, which the listener's stop puts, ends the serving. On a reply queue: #event a notification of the exchange (its progress), #response the response that ends it, #session the legacy session id an initialize opened (before its response), #accepted a notification taken (202), #unknownSession a legacy session the endpoint does not hold (404), #deleted a session ended (200), #ended an exchange the endpoint gives up for its client's cancel (202, no body), #stopped one the end of serving left unanswered (503), #failed one whose message the endpoint failed on (500)."
Class {
	#name : #McpHttpItem,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #exchange, #text, #session, #reply, #modern ],
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpHttpItem class >> kind: aSymbol exchange: anIdOrNil text: aTextOrNil session: aSessionOrNil reply: aReferenceOrNil modern: aBoolean [
	^ self basicNew setKind: aSymbol exchange: anIdOrNil text: aTextOrNil session: aSessionOrNil reply: aReferenceOrNil modern: aBoolean; complete
]

{ #category : #'instance creation' }
McpHttpItem class >> kind: aSymbol [
	"A mark with nothing more: #accepted, #unknownSession, #deleted, #ended, #end."
	^ self kind: aSymbol exchange: nil text: nil session: nil reply: nil modern: false
]

{ #category : #'instance creation' }
McpHttpItem class >> kind: aSymbol text: aText [
	"A reply carrying a text: #event, #response, #session."
	^ self kind: aSymbol exchange: nil text: aText session: nil reply: nil modern: false
]

{ #category : #'instance creation' }
McpHttpItem class >> kind: aSymbol exchange: anId [
	"An inbox item about an exchange: #cancel, #gone."
	^ self kind: aSymbol exchange: anId text: nil session: nil reply: nil modern: false
]

{ #category : #initialization }
McpHttpItem >> setKind: aSymbol exchange: anIdOrNil text: aTextOrNil session: aSessionOrNil reply: aReferenceOrNil modern: aBoolean [
	kind := aSymbol.
	exchange := anIdOrNil.
	text := aTextOrNil.
	session := aSessionOrNil.
	reply := aReferenceOrNil.
	modern := aBoolean
]

{ #category : #accessing }
McpHttpItem >> kind [
	^ kind
]

{ #category : #accessing }
McpHttpItem >> exchange [
	^ exchange
]

{ #category : #accessing }
McpHttpItem >> text [
	^ text
]

{ #category : #accessing }
McpHttpItem >> session [
	^ session
]

{ #category : #accessing }
McpHttpItem >> reply [
	^ reply
]

{ #category : #accessing }
McpHttpItem >> isModern [
	^ modern == true
]

{ #category : #printing }
McpHttpItem >> printOn: aStream [
	"The kind alone: a message may hold sources and print strings, a session id is the client's."
	aStream nextPutAll: 'an McpHttpItem('; print: kind; nextPut: $)
]
