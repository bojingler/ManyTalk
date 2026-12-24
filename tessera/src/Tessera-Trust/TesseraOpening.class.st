"I am one side of the opening of a secure channel (TESSERA §6.5.4; edition 16 R9.4), above a carrier whose handshake is done and apart from every socket: message answers the bytes this side sends, receive: judges the bytes the other side sent, and channel answers the open channel (TesseraChannel) once the peer's have verified. The initiator, side 0, sends first; the responder, side 1, judges what came and then sends its own.

The initiator knows whom it opens to and in which role each speaks (initiate:role:to:role:exporter:). The responder learns it from the context it is sent, in which it must find itself, in a role it holds, and the initiator in a role that the path admits (respond:admitting:exporter:, whose block takes the context and answers a Boolean). exporter is a block that answers the carrier's exporter of 48 bytes for a context digest: the binding, which nothing but this connection has.

receive: checks in this order, the cheap before the costly: five elements within the opening bound; the context; the issuer, under the trust root; the floor, installed where it is higher (TesseraMachineTrust meetFloor:issuer:); the peer's credential under the floor then held, its machine and role those of the context; the proof; and that this side's own credential still stands, since the floor may have come with the message. Any failure is TesseraTrustRefused, on which the connection is closed and nothing is sent.

What the initiator's proof names as its peer's credential is the port's reading until the specification says it: the initiator proves before it has seen that credential, so its proof names none, as the responder's names none to an enrollee (credentialNamedBy:; a finding of 2026-12-24)."
Class {
	#name : #TesseraOpening,
	#superclass : #IdentityObject,
	#instVars : [ 'trust', 'side', 'exporter', 'admission', 'own', 'issuer', 'keyName', 'context', 'binding', 'peer' ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraOpening class >> initiate: aTrust role: aRole to: aMachineId role: aPeerRole exporter: aBlock [
	"The initiator's side: the machine of aTrust, a TesseraMachineTrust with a credential that stands, opens in the role aRole a channel to aMachineId in the role aPeerRole. TesseraTrustRefused where it holds no such credential or not that role: it opens nothing then (§6.5.4, 'Ending')."
	^ self new setTrust: aTrust side: 0 exporter: aBlock; nameSelf: aRole peer: aMachineId role: aPeerRole; yourself
]

{ #category : #'instance creation' }
TesseraOpening class >> respond: aTrust admitting: aBlock exporter: anotherBlock [
	"The responder's side: aBlock answers whether this path admits a TesseraChannelContext, by the roles and machines it names (§6.5.3, 'Role confinement')."
	^ self new setTrust: aTrust side: 1 exporter: anotherBlock; admitting: aBlock; yourself
]

{ #category : #initialization }
TesseraOpening >> admitting: aBlock [
	admission := aBlock
]

{ #category : #private }
TesseraOpening >> binding [
	"The binding of the connection: the carrier's exporter over the context (R9.4, 'Binding')."
	binding isNil ifTrue: [ binding := exporter value: context exporterContext ].
	^ binding
]

{ #category : #accessing }
TesseraOpening >> channel [
	"The open channel, once the peer's message has verified; nil before. A responder has it from then on, and sends its own message before anything else."
	peer isNil ifTrue: [ ^ nil ].
	^ TesseraChannel context: context side: side own: (TesseraCredentialRecord of: own) peer: (TesseraCredentialRecord of: peer)
]

{ #category : #accessing }
TesseraOpening >> context [
	"The TesseraChannelContext, or nil at a responder that was sent none yet."
	^ context
]

{ #category : #private }
TesseraOpening >> credentialNamedBy: aSide [
	"The identity that the proof of side aSide names as its peer's credential (R9.4, 'Proof'). The responder's names the credential the initiator presented. The initiator's names none: its opening message is the first on the connection, and the responder's credential comes only with the answer to it."
	aSide = 0 ifTrue: [ ^ nil ].
	^ side = 0 ifTrue: [ own identity ] ifFalse: [ peer identity ]
]

{ #category : #opening }
TesseraOpening >> message [
	"This side's opening message, its length before it: { signed MCRED. signed ISSUER. context. signed CHPROOF. signed FLOOR } (R9.4). A responder has judged the initiator's first."
	| body |
	(side = 1 and: [ peer isNil ]) ifTrue: [ ^ TesseraTrustRefused new signal: 'the initiator opens first' ].
	self requireStanding.
	body := TesseraTce encode: {
		TesseraTrustRecords partsOfSigned: own signed.
		TesseraTrustRecords partsOfSigned: issuer signed.
		context bytes.
		TesseraTrustRecords partsOfSigned: self proof.
		TesseraTrustRecords partsOfSigned: trust floor signed }.
	^ (TesseraTrustRecords openingPrefixOf: body size) , body
]

{ #category : #initialization }
TesseraOpening >> nameSelf: aRole peer: aMachineId role: aPeerRole [
	(own hasRoleKind: aRole first scope: (aRole at: 2)) ifFalse: [ ^ TesseraTrustRefused new signal: 'a role this machine does not hold' ].
	context := TesseraChannelContext of: (TesseraTrustRecords
		channelContextSuite: trust suite suiteNumber
		profile: TesseraProfile channelProfile
		deployment: trust deployment
		lineage: trust lineage
		initiator: { trust machineId. aRole }
		responder: { aMachineId. aPeerRole })
]

{ #category : #private }
TesseraOpening >> partsOf: someBytes [
	"The five elements of an opening message (R9.4)."
	| parts |
	someBytes size > TesseraProfile openingBound ifTrue: [ ^ TesseraTrustRefused new signal: 'an opening message over the opening bound' ].
	parts := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(parts isArray and: [ parts size = 5 ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: no opening message' ].
	^ parts
]

{ #category : #accessing }
TesseraOpening >> peer [
	"The peer's credential once its opening message verified, or nil."
	^ peer
]

{ #category : #private }
TesseraOpening >> proof [
	"This side's signed CHPROOF."
	^ trust suite
		signRecord: (TesseraTrustRecords channelProofSide: side binding: self binding own: own identity peer: (self credentialNamedBy: side))
		key: keyName
]

{ #category : #opening }
TesseraOpening >> receive: someBytes [
	"Judge the other side's opening message, someBytes without the length before it; my class comment gives the order. TesseraTrustRefused on any failure, and the caller closes the connection."
	| parts itsIssuer its |
	peer isNil ifFalse: [ ^ TesseraTrustRefused new signal: 'a second opening message' ].
	parts := self partsOf: someBytes.
	self takeContext: (parts at: 3).
	itsIssuer := trust issuerFrom: (TesseraTce encode: (parts at: 2)).
	trust meetFloor: (TesseraTce encode: (parts at: 5)) issuer: itsIssuer.
	its := trust judge: (TesseraTce encode: (parts at: 1)) issuer: itsIssuer.
	self requireNamed: its.
	(TesseraChannelProof fromSigned: (TesseraTce encode: (parts at: 4)))
		verifiedWith: trust suite
		side: 1 - side
		binding: self binding
		credential: its
		peer: (self credentialNamedBy: 1 - side).
	self requireStanding.
	peer := its
]

{ #category : #private }
TesseraOpening >> requireNamed: aCredential [
	"Refuse a credential that is not the context's peer's, or that lacks the role it claims there (R9.4, 'Proof')."
	| machine role |
	machine := side = 0 ifTrue: [ context responder ] ifFalse: [ context initiator ].
	role := side = 0 ifTrue: [ context responderRole ] ifFalse: [ context initiatorRole ].
	aCredential machineId = machine ifFalse: [ ^ TesseraTrustRefused new signal: 'a credential of another machine than the context names' ].
	(aCredential hasRoleKind: role first scope: (role at: 2)) ifFalse: [ ^ TesseraTrustRefused new signal: 'a role that the credential does not hold' ]
]

{ #category : #private }
TesseraOpening >> requireStanding [
	"Refuse to open or to go on under a credential of this machine that its floor refuses (§6.5.4, 'Ending': it opens none until it holds one that the floor accepts)."
	(trust stands: own) ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine''s own credential does not stand' ]
]

{ #category : #initialization }
TesseraOpening >> setTrust: aTrust side: aSide exporter: aBlock [
	"The credential this side opens with is the one it holds now; one renewed meanwhile opens the next channel."
	trust := aTrust.
	side := aSide.
	exporter := aBlock.
	own := aTrust credential.
	issuer := aTrust issuer.
	keyName := aTrust keyName.
	self requireStanding
]

{ #category : #accessing }
TesseraOpening >> side [
	^ side
]

{ #category : #private }
TesseraOpening >> takeContext: someBytes [
	"The initiator is sent back the very bytes it sent. The responder takes the context it is sent once it is of this suite, profile version, deployment and lineage, is a channel's and no enrollment's, names this machine as the responder in a role it holds, and is admitted by the path."
	| sent |
	side = 0 ifTrue: [
		someBytes = context bytes ifFalse: [ ^ TesseraTrustRefused new signal: 'another context than the one sent' ].
		^ self ].
	sent := TesseraChannelContext fromBytes: someBytes.
	trust requireMine: sent naming: 'a context'.
	sent profile = TesseraProfile channelProfile ifFalse: [ ^ TesseraTrustRefused new signal: 'a context of another profile version' ].
	sent isEnrollment ifTrue: [ ^ TesseraTrustRefused new signal: 'an enrollee opens no channel' ].
	sent responder = trust machineId ifFalse: [ ^ TesseraTrustRefused new signal: 'a context that names another responder' ].
	(own hasRoleKind: sent responderRole first scope: (sent responderRole at: 2)) ifFalse: [ ^ TesseraTrustRefused new signal: 'a role this machine does not hold' ].
	(admission value: sent) ifFalse: [ ^ TesseraTrustRefused new signal: 'a role that this path does not admit' ].
	context := sent
]
