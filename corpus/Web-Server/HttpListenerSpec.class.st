"I carry what the listener actor of an HttpServer is built from (ADR-008, ADR-017 J): the arguments: of its ActorSpec, which must be deeply shareable — so I am a value, and every field is one: handle, the SmallInteger of the listener the spawning process bound (mt-net handles are plain numbers, like the connection handles that cross into connection tasks); port, the port it is bound to; token, the session token's text; assetsDir, the directory the assets are served from, or nil for the embedded ones; sourcesWriter, the reference of the SourcesWriter actor manytalk serve --sources-dir spawns (ADR-021 D.6; an ActorReference, a protocol object), or nil; sessionClass, the class whose on: builds each WebSocket session (a class crosses every boundary), or nil; since slice WS-MC3, mcpRoute, the route of /mcp under manytalk serve --mcp (an HttpMcpRoute, a value: the MCP token's text, the endpoint inbox's SharedReference and the exchange class; ADR-035 C.5, D.3), or nil. HttpServer >> spawnListener builds me; HttpServer class >> newActorBehaviour: reads me in the actor's init turn. Since slice WS-MV3b key, the key that hands the listener over to the actor (NetSocket class >> handOver:), which its init turn claims, or nil."
Class {
	#name : #HttpListenerSpec,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #handle, #port, #token, #assetsDir, #sourcesWriter, #sessionClass, #mcpRoute, #key ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
HttpListenerSpec class >> handle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sessionClass: aClassOrNil [
	^ self handle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: nil sessionClass: aClassOrNil
]

{ #category : #'instance creation' }
HttpListenerSpec class >> handle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: aWriterReferenceOrNil sessionClass: aClassOrNil [
	^ self handle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: aWriterReferenceOrNil sessionClass: aClassOrNil mcpRoute: nil
]

{ #category : #'instance creation' }
HttpListenerSpec class >> handle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: aWriterReferenceOrNil sessionClass: aClassOrNil mcpRoute: aRouteOrNil [
	^ self basicNew
		setHandle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: aWriterReferenceOrNil sessionClass: aClassOrNil;
		setMcpRoute: aRouteOrNil;
		complete
]

{ #category : #initialization }
HttpListenerSpec >> setHandle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: aWriterReferenceOrNil sessionClass: aClassOrNil [
	handle := aHandle.
	port := aPort.
	token := aTokenText.
	assetsDir := aPathStringOrNil.
	sourcesWriter := aWriterReferenceOrNil.
	sessionClass := aClassOrNil
]

{ #category : #initialization }
HttpListenerSpec >> setMcpRoute: aRouteOrNil [
	mcpRoute := aRouteOrNil
]

{ #category : #initialization }
HttpListenerSpec >> setKey: aKeyOrNil [
	key := aKeyOrNil
]

{ #category : #accessing }
HttpListenerSpec >> key [
	"The key that hands the listener over to the actor (slice WS-MV3b), or nil."
	^ key
]

{ #category : #'instance creation' }
HttpListenerSpec class >> handle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: aWriterReferenceOrNil sessionClass: aClassOrNil mcpRoute: aRouteOrNil key: aKeyOrNil [
	"The spec with the key that hands the listener over to the actor (slice WS-MV3b)."
	^ self basicNew
		setHandle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: aWriterReferenceOrNil sessionClass: aClassOrNil;
		setMcpRoute: aRouteOrNil;
		setKey: aKeyOrNil;
		complete
]

{ #category : #accessing }
HttpListenerSpec >> mcpRoute [
	"The route of /mcp (an HttpMcpRoute), or nil without --mcp."
	^ mcpRoute
]

{ #category : #accessing }
HttpListenerSpec >> handle [
	"The SmallInteger handle of the bound listener."
	^ handle
]

{ #category : #accessing }
HttpListenerSpec >> port [
	^ port
]

{ #category : #accessing }
HttpListenerSpec >> token [
	"The session token's text."
	^ token
]

{ #category : #accessing }
HttpListenerSpec >> assetsDir [
	^ assetsDir
]

{ #category : #accessing }
HttpListenerSpec >> sourcesWriter [
	"The reference of the sources writer actor, or nil (manytalk serve without --sources-dir)."
	^ sourcesWriter
]

{ #category : #accessing }
HttpListenerSpec >> sessionClass [
	^ sessionClass
]

{ #category : #printing }
HttpListenerSpec >> printOn: aStream [
	"Never the token (SECURITY.md)."
	aStream nextPutAll: 'an HttpListenerSpec(port '; print: port; nextPut: $)
]
