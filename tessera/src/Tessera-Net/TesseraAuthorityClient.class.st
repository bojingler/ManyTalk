"I am a channel to the identity authority's process (TesseraAuthorityLoop; TM4's slice 4f4), blocking, as a caller's TesseraNodeClient is: each request is a frame out and its answer a frame back (TesseraFrames, TesseraAuthorityWire). to:port:role:over: opens it in one role of this machine (§6.5.4; TM7's slice 7d), and the authority answers what that role may ask for (TesseraWireRoles): facts the deployment's eleven facts, from which a node builds its home's configuration and its lease holder; sessionFor: a session's statement issued to a caller, asked for in that caller's own role; lease:within: a voter's lease request sent and its grant's statement awaited, for the tests (a node's loop sends its requests and reads their grants without waiting, TesseraNodeLoop); attest:as: a session's statement anew (§6.5.5, 'Re-attestation'); act:argument:key:within: an operator's act, for a caller the authority obeys (TesseraAdministrator).

A refusal signals TesseraAuthorityRefused with the authority's reason."
Class {
	#name : #TesseraAuthorityClient,
	#superclass : #TesseraWireClient,
	#category : 'Tessera-Net'
}

{ #category : #bounds }
TesseraAuthorityClient class >> answerMillis [
	"How long I wait for an answer."
	^ 5000
]

{ #category : #requests }
TesseraAuthorityClient >> ask: someBytes [
	"Send a request and answer what its answer says (TesseraAuthorityWire answerFrom:)."
	self send: someBytes.
	^ self next
]

{ #category : #requests }
TesseraAuthorityClient >> expect: aKind from: anAnswer [
	anAnswer first = aKind ifFalse: [ ^ TesseraFrameError new signal: 'an answer of the authority that is not ' , aKind printString ].
	^ anAnswer
]

{ #category : #requests }
TesseraAuthorityClient >> facts [
	"The deployment's facts: { deployment. timeline. home. oidRange. effectRange. credential. floor. groupNumber. servingEpoch. machines. leaseMillis }, and where this machine's trust is of a later recovery lineage, those that go with one (TesseraAuthorityWire deploymentRequestIn:)."
	^ (self expect: #facts from: (self ask: (TesseraAuthorityWire deploymentRequestIn: connections trust lineage))) at: 2
]

{ #category : #requests }
TesseraAuthorityClient >> lease: aRequest within: someMillis [
	"Send the lease request { holder. group. request } and answer its grant's statement once the authority committed it, waiting someMillis at most for each answer (tests); answers to other requests are passed over."
	| var answer |
	self send: (TesseraAuthorityWire leaseRequest: aRequest).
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
	link write: someBytes
]

{ #category : #requests }
TesseraAuthorityClient >> sessionFor: aCallerName [
	"The statement of a session the authority issued to aCallerName (type 1)."
	^ (self expect: #session from: (self ask: (TesseraAuthorityWire sessionRequest: aCallerName))) at: 2
]

{ #category : #requests }
TesseraAuthorityClient >> nextWithin: someMillis [
	"The next answer on the channel, within someMillis (a NetError when none comes); a refusal signals TesseraAuthorityRefused."
	| answer |
	answer := TesseraAuthorityWire answerFrom: (link nextPayloadWithin: someMillis).
	answer first = #refused ifTrue: [ ^ TesseraAuthorityRefused new signal: (answer at: 3) ].
	^ answer
]

{ #category : #requests }
TesseraAuthorityClient >> close: aSession as: aCallerName [
	"Close aSession at the authority at its caller aCallerName's request (§1.5 L834: 'close at the authority to close everywhere'; wire record 3, closeRequest:session:; TM6's slice 6k): the authority's certification of the closed run that holds it (type 3). Homes learn of it from their own requests for certification (TesseraNodeLoop askCertification:)."
	^ (self expect: #closed from: (self ask: (TesseraAuthorityWire closeRequest: aCallerName session: aSession))) at: 2
]

{ #category : #'instance creation' }
TesseraAuthorityClient class >> to: aMachineId port: aPort role: aRole over: someConnections [
	"A client of the authority on the machine aMachineId, this machine speaking in the role aRole; nil where no channel opens."
	^ self to: aMachineId port: aPort role: aRole peerRole: TesseraTrustRecords identityAuthority over: someConnections
]

{ #category : #'instance creation' }
TesseraAuthorityClient class >> to: aMachineId port: aPort role: aRole over: someConnections within: someMillis [
	"A client as to:port:role:over: makes it, tried again for at most someMillis."
	^ self to: aMachineId port: aPort role: aRole peerRole: TesseraTrustRecords identityAuthority over: someConnections within: someMillis
]

{ #category : #requests }
TesseraAuthorityClient >> renewal [
	"The issuer's answer to a renewal of the credential I opened my channel under: { the signed issuer. the newest signed floor. the signed credential. the identifiers of the rotation orders that name this machine. the signed credential of the identity authority } (TesseraMachineTrust takeRenewal:). Asked for again at the same epoch it is the same."
	^ (self expect: #renewed from: (self ask: TesseraAuthorityWire renewalRequest)) at: 2
]

{ #category : #requests }
TesseraAuthorityClient >> attest: aSession as: aCallerName [
	"The statement, signed anew, that the authority issued aSession to aCallerName (type 1; §6.5.5, 'Re-attestation')."
	^ (self expect: #session from: (self ask: (TesseraAuthorityWire attestRequest: aCallerName session: aSession))) at: 2
]

{ #category : #requests }
TesseraAuthorityClient >> act: aName argument: anArgument key: aKey within: someMillis [
	"An operator's act (TesseraAuthorityWire acts): the authority's account of the machine it concerned (TesseraIssuingAuthority accountOf:words:). A revocation may wait at the authority for the machines in reach, for an opening deadline at most, before it is answered."
	self send: (TesseraAuthorityWire actRequest: aName argument: anArgument key: aKey).
	^ (self expect: #account from: (self nextWithin: someMillis)) at: 2
]

{ #category : #restoring }
TesseraAuthorityClient >> step: aName argument: anArgument key: aKey within: someMillis [
	"What the authority answers to a step of a restoration (TesseraAuthorityWire stepRequest:argument:key:)."
	| answer |
	self send: (TesseraAuthorityWire stepRequest: aName argument: anArgument key: aKey).
	answer := self expect: #step from: (self nextWithin: someMillis).
	(answer at: 2) == aName ifFalse: [ ^ TesseraFrameError new signal: 'an answer to another step than ' , aName ].
	^ answer at: 3
]
