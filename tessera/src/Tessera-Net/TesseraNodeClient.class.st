"I am a caller's connection to a node in another process (TesseraNodeServer): each delivery is a frame out and its answer a frame back (TesseraFrames, TesseraWire). hello answers { timeline. homeId. rootOid }, from which the caller builds its keys and bindings (TesseraRecords); sessionFor: a session's statement issued to a caller; submit:, lookUp: and query:references: the home's TesseraResponse, as the home's actor answers it; entriesFrom: the group's committed log, each entry verified, for a harness (T27). send: delivers without reading the answer, a harness's lost reply (§8). A connection that cannot be made answers nil from connectToPort:; one that breaks, or an answer that cannot be read, signals NetError or TesseraFrameError, and the caller retries under the same key (§1.4). Told a home (home:), every delivery I make names it (TesseraWire delivery:toHome:), for a node that runs replicas of several homes of its group (TM5's slice 5i1); told none, my deliveries go to the node's first home."
Class {
	#name : #TesseraNodeClient,
	#superclass : #IdentityObject,
	#instVars : [ 'socket', 'home' ],
	#category : 'Tessera-Net'
}

{ #category : #bounds }
TesseraNodeClient class >> answerMillis [
	"How long a caller waits for an answer."
	^ 60000
]

{ #category : #bounds }
TesseraNodeClient class >> connectMillis [
	^ 5000
]

{ #category : #'instance creation' }
TesseraNodeClient class >> connectToPort: aPort [
	"A client of the node listening on the loopback port aPort, or nil when no connection is made."
	| connected |
	connected := NetSocket connectToPort: aPort timeoutMillis: self connectMillis.
	connected ifNil: [ ^ nil ].
	^ self new setSocket: connected
]

{ #category : #delivering }
TesseraNodeClient >> ask: someBytes [
	TesseraFrames write: (self named: someBytes) on: socket.
	^ TesseraWire answerFrom: (TesseraFrames readFrom: socket timeout: self class answerMillis)
]

{ #category : #delivering }
TesseraNodeClient >> close [
	socket close
]

{ #category : #delivering }
TesseraNodeClient >> hello [
	^ self ask: TesseraWire hello
]

{ #category : #delivering }
TesseraNodeClient >> lookUp: anAttempt [
	^ self ask: (TesseraWire lookUp: anAttempt)
]

{ #category : #delivering }
TesseraNodeClient >> query: someBytes references: somePairs [
	^ self ask: (TesseraWire query: someBytes references: somePairs)
]

{ #category : #delivering }
TesseraNodeClient >> sessionFor: aCallerName [
	^ self ask: (TesseraWire session: aCallerName)
]

{ #category : #initialization }
TesseraNodeClient >> setSocket: aSocket [
	socket := aSocket
]

{ #category : #delivering }
TesseraNodeClient >> submit: anAttempt [
	^ self ask: (TesseraWire submit: anAttempt)
]

{ #category : #requests }
TesseraNodeClient class >> attemptFor: someFacts send: aSelector with: someArguments caller: aCallerName statement: aStatement token: aToken attempt: anInteger [
	"A keyed request of edition 16's send form to the root a node's facts { timeline. homeId. rootOid } name, under the session aStatement issued to aCallerName, declaring nothing: its key, binding and statement (TesseraRecords; §1.4)."
	^ self attemptFor: someFacts send: aSelector with: someArguments reading: #() caller: aCallerName statement: aStatement token: aToken attempt: anInteger
]

{ #category : #requests }
TesseraNodeClient class >> queryFor: someFacts send: aSelector with: someArguments [
	"The canonical bytes of a strict query of the root a node's facts name (§2.3)."
	^ TesseraTce encode: (TesseraRecords queryReceiver: (self rootOf: someFacts) operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments declared: #())
]

{ #category : #requests }
TesseraNodeClient class >> rootOf: someFacts [
	^ TesseraQualifiedReference timeline: someFacts first oid: (someFacts at: 3)
]

{ #category : #'instance creation' }
TesseraNodeClient class >> connectToPort: aPort within: someMillis [
	"A client of the node on aPort, trying again every 100 ms while it does not yet listen, for at most someMillis; nil when none is made."
	| var client var waited |
	waited := 0.
	[ client := self connectToPort: aPort.
	  client isNil and: [ waited < someMillis ] ] whileTrue: [
		SystemClock sleepMillis: 100.
		waited := waited + 100 ].
	^ client
]

{ #category : #delivering }
TesseraNodeClient >> entriesFrom: anIndex [
	"The group's committed entries from anIndex on, as the node's replica has them, each verified (TesseraLogEntry): a harness's evidence for the checker (T27)."
	^ self ask: (TesseraWire entriesFrom: anIndex)
]

{ #category : #delivering }
TesseraNodeClient >> send: someBytes [
	"Deliver someBytes, a delivery of the wire (TesseraWire), naming my home where I was told one, without reading its answer: a harness's lost reply (§8). The node runs the delivery all the same; its answer finds the connection closed once the caller closes it."
	TesseraFrames write: (self named: someBytes) on: socket
]

{ #category : #initialization }
TesseraNodeClient >> home: aHome [
	"Name the home aHome in every delivery from now on (nil: none)."
	home := aHome
]

{ #category : #delivering }
TesseraNodeClient >> named: someBytes [
	"someBytes, naming my home where I was told one."
	home isNil ifTrue: [ ^ someBytes ].
	^ TesseraWire delivery: someBytes toHome: home
]

{ #category : #requests }
TesseraNodeClient class >> attemptFor: someFacts send: aSelector with: someArguments reading: someReferences caller: aCallerName statement: aStatement token: aToken attempt: anInteger [
	"A keyed request of edition 16's send form to the root a node's facts { timeline. homeId. rootOid } name, under the session aStatement issued to aCallerName, its binding declaring someReferences (TesseraQualifiedReference each) for reading (§1.2 rule 2; TM5's slice 5i3): its key, binding and statement (TesseraRecords; §1.4)."
	| session key binding |
	session := (TesseraStatement fromSigned: aStatement) body first.
	key := TesseraTce encode: (TesseraRecords keyTimeline: someFacts first home: (someFacts at: 2) caller: aCallerName utf8Encoded session: session token: aToken utf8Encoded).
	binding := TesseraTce encode: (TesseraRecords bindingReceiver: (self rootOf: someFacts) operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments preconditions: #() declared: (TesseraRecords declared: (someReferences collect: [ :each | { 1. each } ]) asArray)).
	^ TesseraAttempt key: key binding: binding statement: aStatement attempt: anInteger
]
