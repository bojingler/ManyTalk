"I carry what the listener actor of an HttpServer is built from (ADR-008, ADR-017 J): the arguments: of its ActorSpec, which must be deeply shareable — so I am a value, and every field is one: handle, the SmallInteger of the listener the spawning process bound (mt-net handles are plain numbers, like the connection handles that cross into connection tasks); port, the port it is bound to; token, the session token's text; assetsDir, the directory the assets are served from, or nil for the embedded ones; sourcesWriter, the reference of the SourcesWriter actor manytalk serve --sources-dir spawns (ADR-021 D.6; an ActorReference, a protocol object), or nil; sessionClass, the class whose on: builds each WebSocket session (a class crosses every boundary), or nil. HttpServer >> spawnListener builds me; HttpServer class >> newActorBehaviour: reads me in the actor's init turn."
Class {
	#name : #HttpListenerSpec,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #handle, #port, #token, #assetsDir, #sourcesWriter, #sessionClass ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
HttpListenerSpec class >> handle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sessionClass: aClassOrNil [
	^ self handle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: nil sessionClass: aClassOrNil
]

{ #category : #'instance creation' }
HttpListenerSpec class >> handle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: aWriterReferenceOrNil sessionClass: aClassOrNil [
	^ self basicNew
		setHandle: aHandle port: aPort token: aTokenText assetsDir: aPathStringOrNil sourcesWriter: aWriterReferenceOrNil sessionClass: aClassOrNil;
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
