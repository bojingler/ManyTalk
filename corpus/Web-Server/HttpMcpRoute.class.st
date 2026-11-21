"What the listener of manytalk serve --mcp needs of the MCP endpoint's route, /mcp (ADR-035 C.5, D.3; slice WS-MC3), carried into the listener actor (HttpListenerSpec) and every connection task, so I am a value whose fields are values: token, the MCP token's text — a token of its own, never the page's (the administrator's decision D119, question 9), presented only as Authorization: Bearer on /mcp, compared in constant time and never printed —; inbox, the SharedReference of the endpoint's inbox, a queue of many producers (the connection tasks, which put each exchange on it, and the listener, whose stop puts the end of serving) and one consumer (the endpoint's carrier, McpHttp); and exchangeClass, the class whose serve:on:route:port: runs one exchange of /mcp in a connection task (McpHttpExchange, in Mcp-Server, which this package does not require: a class crosses every boundary as the session class does). HttpRequestHandler checks Host, Origin and the token before it hands a request on."
Class {
	#name : #HttpMcpRoute,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #token, #inbox, #exchangeClass ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
HttpMcpRoute class >> token: aTokenText inbox: anInboxReference exchangeClass: aClass [
	^ self basicNew setToken: aTokenText inbox: anInboxReference exchangeClass: aClass; complete
]

{ #category : #initialization }
HttpMcpRoute >> setToken: aTokenText inbox: anInboxReference exchangeClass: aClass [
	token := aTokenText.
	inbox := anInboxReference.
	exchangeClass := aClass
]

{ #category : #accessing }
HttpMcpRoute >> token [
	"The MCP token's text: the handler compares a presented bearer with it in constant time (SessionToken >> matches:)."
	^ token
]

{ #category : #accessing }
HttpMcpRoute >> inbox [
	"The SharedReference of the endpoint's inbox."
	^ inbox
]

{ #category : #accessing }
HttpMcpRoute >> exchangeClass [
	^ exchangeClass
]

{ #category : #printing }
HttpMcpRoute >> printOn: aStream [
	"Never the token (ADR-035 D.8)."
	aStream nextPutAll: 'an HttpMcpRoute'
]
