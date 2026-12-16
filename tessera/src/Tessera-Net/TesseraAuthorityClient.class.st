"I am a connection to the identity authority's process (TesseraAuthorityLoop; TM4's slice 4f4), blocking, as a caller's TesseraNodeClient is: each request is a frame out and its answer a frame back (TesseraFrames, TesseraAuthorityWire). facts answers the deployment's eleven facts, from which a node builds its home's configuration and its lease holder; sessionFor: a session's statement issued to a caller; lease:within: a voter's lease request sent and its grant's statement awaited, for the tests (a node's loop sends its requests and reads their grants without waiting, TesseraNodeLoop). A refusal signals TesseraAuthorityRefused with the authority's reason. A connection that cannot be made answers nil from connectToPort:; one that breaks, or an answer that cannot be read, signals NetError or TesseraFrameError."
Class {
	#name : #TesseraAuthorityClient,
	#superclass : #IdentityObject,
	#instVars : [ 'socket' ],
	#category : 'Tessera-Net'
}

{ #category : #bounds }
TesseraAuthorityClient class >> answerMillis [
	"How long I wait for an answer."
	^ 5000
]

{ #category : #bounds }
TesseraAuthorityClient class >> connectMillis [
	^ 2000
]

{ #category : #'instance creation' }
TesseraAuthorityClient class >> connectToPort: aPort [
	"A client of the authority listening on the loopback port aPort, or nil when no connection is made (a port nobody listens on, or one not granted, T32)."
	| connected |
	connected := [ NetSocket connectToPort: aPort timeoutMillis: self connectMillis ] on: NetError do: [ :e | e return: nil ].
	connected isNil ifTrue: [ ^ nil ].
	^ self new setSocket: connected
]

{ #category : #'instance creation' }
TesseraAuthorityClient class >> connectToPort: aPort within: someMillis [
	"A client of the authority on aPort, trying again every 100 ms while it does not yet listen, for at most someMillis; nil when none is made."
	| var client var waited |
	waited := 0.
	[ client := self connectToPort: aPort.
	  client isNil and: [ waited < someMillis ] ] whileTrue: [
		SystemClock sleepMillis: 100.
		waited := waited + 100 ].
	^ client
]

{ #category : #requests }
TesseraAuthorityClient >> ask: someBytes [
	"Send a request and answer what its answer says (TesseraAuthorityWire answerFrom:)."
	TesseraFrames write: someBytes on: socket.
	^ self next
]

{ #category : #requests }
TesseraAuthorityClient >> close [
	socket close
]

{ #category : #requests }
TesseraAuthorityClient >> expect: aKind from: anAnswer [
	anAnswer first = aKind ifFalse: [ ^ TesseraFrameError new signal: 'an answer of the authority that is not ' , aKind printString ].
	^ anAnswer
]

{ #category : #requests }
TesseraAuthorityClient >> facts [
	"The deployment's facts: { deployment. timeline. home. oidRange. effectRange. credential. floor. groupNumber. servingEpoch. machines. leaseMillis }."
	^ (self expect: #facts from: (self ask: TesseraAuthorityWire deploymentRequest)) at: 2
]

{ #category : #requests }
TesseraAuthorityClient >> lease: aRequest within: someMillis [
	"Send the lease request { holder. group. request } and answer its grant's statement once the authority committed it, waiting someMillis at most for each answer (tests); answers to other requests are passed over."
	| var answer |
	TesseraFrames write: (TesseraAuthorityWire leaseRequest: aRequest) on: socket.
	answer := self nextWithin: someMillis.
	[ answer first = #grant and: [ (answer at: 2) = (aRequest at: 3) ] ] whileFalse: [ answer := self nextWithin: someMillis ].
	^ answer at: 3
]

{ #category : #requests }
TesseraAuthorityClient >> next [
	"The next answer on the connection, within answerMillis (nextWithin:)."
	^ self nextWithin: self class answerMillis
]

{ #category : #requests }
TesseraAuthorityClient >> send: someBytes [
	"Send a request without reading its answer."
	TesseraFrames write: someBytes on: socket
]

{ #category : #requests }
TesseraAuthorityClient >> sessionFor: aCallerName [
	"The statement of a session the authority issued to aCallerName (type 1)."
	^ (self expect: #session from: (self ask: (TesseraAuthorityWire sessionRequest: aCallerName))) at: 2
]

{ #category : #initialization }
TesseraAuthorityClient >> setSocket: aSocket [
	socket := aSocket
]

{ #category : #requests }
TesseraAuthorityClient >> nextWithin: someMillis [
	"The next answer on the connection, within someMillis (a NetError when none comes); a refusal signals TesseraAuthorityRefused."
	| answer |
	answer := TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: someMillis).
	answer first = #refused ifTrue: [ ^ TesseraAuthorityRefused new signal: (answer at: 3) ].
	^ answer
]

{ #category : #requests }
TesseraAuthorityClient >> close: aSession as: aCallerName [
	"Close aSession at the authority at its caller aCallerName's request (§1.5 L822: 'close at the authority to close everywhere'; wire record 3, closeRequest:session:; TM6's slice 6k): the authority's certification that it is closed there (type 2). Homes learn of it from their own requests for certification (TesseraNodeLoop askCertification:)."
	^ (self expect: #closed from: (self ask: (TesseraAuthorityWire closeRequest: aCallerName session: aSession))) at: 2
]
