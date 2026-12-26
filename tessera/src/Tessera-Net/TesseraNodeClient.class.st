"I am a caller's channel to a node in another process (TesseraNodeServer), opened in the caller's role to a replica of the group (to:port:role:peerRole:over:; TM7's slice 7d): each delivery is a frame out and its answer a frame back (TesseraWire). hello answers { timeline. homeId. rootOid }, from which the caller builds its keys and bindings (TesseraRecords) under a session that the identity authority issued to it (TesseraAuthorityClient sessionFor:); submit:, lookUp: and query:references: answer the home's TesseraResponse, as the home's actor answers it; entriesFrom: the group's committed log, each entry verified, from a node that gives evidence (decision T27). send: delivers without reading the answer, a harness's lost reply (§8). On a channel that breaks, or an answer that cannot be read, the caller asks again under the same key (§1.4). A channel breaks too where the node gives no sign of life for ten seconds after a request (TesseraChannelLink nextPayloadWithin:; TM7's slice 7n); from a node that lives, an answer is waited for up to answerMillis. Told a home (home:), every delivery I make names it (TesseraWire delivery:toHome:), for a node that runs replicas of several homes of its group (TM5's slice 5i1); told none, my deliveries go to the node's first home."
Class {
	#name : #TesseraNodeClient,
	#superclass : #TesseraWireClient,
	#instVars : [ 'home' ],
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

{ #category : #delivering }
TesseraNodeClient >> ask: someBytes [
	self send: someBytes.
	^ self next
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
TesseraNodeClient >> submit: anAttempt [
	^ self ask: (TesseraWire submit: anAttempt)
]

{ #category : #requests }
TesseraNodeClient class >> attemptFor: someFacts send: aSelector with: someArguments caller: aCallerName statement: aStatement token: aToken attempt: anInteger [
	"A keyed request of edition 18's send form to the root a node's facts { timeline. homeId. rootOid } name, under the session aStatement issued to aCallerName, declaring nothing: its key, binding and statement (TesseraRecords; §1.4)."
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

{ #category : #delivering }
TesseraNodeClient >> entriesFrom: anIndex [
	"The group's committed entries from anIndex on, as the node's replica has them, each verified (TesseraLogEntry): a harness's evidence for the checker (T27)."
	^ self ask: (TesseraWire entriesFrom: anIndex)
]

{ #category : #delivering }
TesseraNodeClient >> send: someBytes [
	"Deliver someBytes, a delivery of the wire (TesseraWire), naming my home where I was told one, without reading its answer: a harness's lost reply (§8). The node runs the delivery all the same; its answer finds the channel closed once the caller closes it."
	link write: (self named: someBytes)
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
	"A keyed request of edition 18's send form to the root a node's facts { timeline. homeId. rootOid } name, under the session aStatement issued to aCallerName, its binding declaring someReferences (TesseraQualifiedReference each) for reading (§1.2 rule 2; TM5's slice 5i3): its key, binding and statement (TesseraRecords; §1.4)."
	| session key binding |
	session := (TesseraStatement fromSigned: aStatement) body first.
	key := TesseraTce encode: (TesseraRecords keyTimeline: someFacts first home: (someFacts at: 2) caller: aCallerName utf8Encoded session: session token: aToken utf8Encoded).
	binding := TesseraTce encode: (TesseraRecords bindingReceiver: (self rootOf: someFacts) operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments preconditions: #() declared: (TesseraRecords declared: (someReferences collect: [ :each | { 1. each } ]) asArray)) under: TesseraRecords levelsAroundOutcome.
	^ TesseraAttempt key: key binding: binding statement: aStatement attempt: anInteger
]

{ #category : #delivering }
TesseraNodeClient >> next [
	"What the next answer says, waited for at most answerMillis."
	^ TesseraWire answerFrom: (link nextPayloadWithin: self class answerMillis)
]
