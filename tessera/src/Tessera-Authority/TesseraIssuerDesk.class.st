"I answer the requests to certify a key that reach the issuer's machine, each on a connection of its own (TESSERA §6.5.3, 'Enrollment' and 'Key rotation'; edition 17 R9.5, R9.6), apart from the socket. I have the machine's own trust, whose credential holds the role of the identity authority, the issuer's records (TesseraIssuerRecords), and the name of the enrollment master secret.

answer:exporter: takes the bytes of a request and makes the checks in their order: the context; that the request is of this connection; the enrollment record; the code; and only then a signature. The records judge what passes. The answer, with its length before it, is this machine's opening with the newest floor that the issuer has signed, and the credential. TesseraTrustRefused on any failure: the caller closes the connection and sends nothing, and the words of the refusal stay on this machine. What a request changed is durable in the records before I answer it.

A key rotation that would force the floor up may have to wait until the machines in reach hold a credential at the newest epoch (holdingRises:; TM7's slice 7h): it is then refused as anything else is, nothing recorded, and the machine asks again."
Class {
	#name : #TesseraIssuerDesk,
	#superclass : #IdentityObject,
	#instVars : [ 'trust', 'records', 'masterName', 'holding' ],
	#category : 'Tessera-Authority'
}

{ #category : #testing }
TesseraIssuerDesk class >> isRequest: someBytes [
	"Whether someBytes, the first message on a connection, ask for a key to be certified and not for a channel: an array of four (R9.5, 'Telling the openings apart')."
	| parts |
	parts := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	^ parts isArray and: [ parts size = 4 ]
]

{ #category : #'instance creation' }
TesseraIssuerDesk class >> trust: aTrust records: someRecords master: aSecretName [
	^ self new setTrust: aTrust records: someRecords master: aSecretName
]

{ #category : #answering }
TesseraIssuerDesk >> answer: someBytes exporter: aBlock [
	"The answer to the request someBytes, without the length before it, that came on the connection whose exporter aBlock answers for a context."
	| parts context request binding signed |
	parts := self partsOf: someBytes.
	context := self contextFrom: parts first.
	request := TesseraKeyRequest fromBytes: (parts at: 2).
	binding := aBlock value: context exporterContext.
	(request speaksFor: context binding: binding) ifFalse: [ ^ TesseraTrustRefused new signal: 'a request that is not of this connection' ].
	(records admits: request machineId provisioning: request provisioning) ifFalse: [ ^ TesseraTrustRefused new signal: 'no enabled record of that machine and number' ].
	(trust suite isCode: (parts at: 4) of: request tbs secret: masterName info: (self infoFor: request)) ifFalse: [ ^ TesseraTrustRefused new signal: 'a code that does not verify' ].
	signed := request class == TesseraRotation
		ifTrue: [ self rotated: request signatures: (parts at: 3) ]
		ifFalse: [ self enrolled: request signature: (parts at: 3) ].
	signed isNil ifTrue: [ ^ TesseraTrustRefused new signal: 'a request that the record refuses' ].
	^ self answerIn: context binding: binding issuing: signed
]

{ #category : #private }
TesseraIssuerDesk >> answerIn: aContext binding: aBinding issuing: signedCredential [
	"This machine's opening, whose proof names no credential of the peer, and the credential issued (R9.5, 'Answer')."
	| body |
	trust meetFloor: records floor signed issuer: trust issuer.
	(trust stands: trust credential) ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine''s own credential does not stand' ].
	body := TesseraTce encode: {
		TesseraTrustRecords partsOfSigned: trust credential signed.
		TesseraTrustRecords partsOfSigned: trust issuer signed.
		aContext bytes.
		TesseraTrustRecords partsOfSigned: (trust suite signRecord: (TesseraTrustRecords channelProofSide: 1 binding: aBinding own: trust credential identity peer: nil) key: trust keyName).
		TesseraTrustRecords partsOfSigned: trust floor signed.
		TesseraTrustRecords partsOfSigned: signedCredential }.
	^ (TesseraTrustRecords openingPrefixOf: body size) , body
]

{ #category : #private }
TesseraIssuerDesk >> contextFrom: someBytes [
	"R9.5's check 1."
	| context |
	context := TesseraChannelContext fromBytes: someBytes.
	trust requireMine: context naming: 'a context'.
	context profile = TesseraProfile channelProfile ifFalse: [ ^ TesseraTrustRefused new signal: 'a context of another profile version' ].
	context isEnrollment ifFalse: [ ^ TesseraTrustRefused new signal: 'a request in a context of a channel' ].
	(context responder = trust machineId and: [ context responderRole = TesseraTrustRecords identityAuthority ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'a context that names another responder' ].
	(trust credential notNil and: [ trust credential hasRoleKind: 2 scope: nil ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'a role this machine does not hold' ].
	^ context
]

{ #category : #private }
TesseraIssuerDesk >> enrolled: aRequest signature: aSignature [
	(aRequest isSignature: aSignature with: trust suite by: aRequest publicKey) ifFalse: [ ^ TesseraTrustRefused new signal: 'a request not signed by the key it names' ].
	^ records enroll: aRequest machineId over: aRequest publicKey
]

{ #category : #private }
TesseraIssuerDesk >> infoFor: aRequest [
	"TCE(ESEC), from which the machine's secret is derived (R9.5, 'Enrollment secret')."
	^ TesseraTce encode: (TesseraTrustRecords enrollmentSecretSuite: trust suite suiteNumber deployment: trust deployment lineage: trust lineage machine: aRequest machineId provisioning: aRequest provisioning)
]

{ #category : #private }
TesseraIssuerDesk >> partsOf: someBytes [
	| parts |
	someBytes size > TesseraProfile openingBound ifTrue: [ ^ TesseraTrustRefused new signal: 'a request over the opening bound' ].
	parts := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(parts isArray and: [ parts size = 4 and: [ (parts at: 4) class == ByteArray ] ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: not a request to certify a key' ].
	^ parts
]

{ #category : #private }
TesseraIssuerDesk >> rotated: aRequest signatures: someSignatures [
	((someSignatures isArray and: [ someSignatures size = 2 ])
		and: [ (aRequest isSignature: someSignatures first with: trust suite by: aRequest oldPublicKey)
		and: [ aRequest isSignature: (someSignatures at: 2) with: trust suite by: aRequest newPublicKey ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'a request not signed by both keys it names' ].
	(holding notNil and: [ (records isToRotate: aRequest) and: [ holding value: aRequest machineId ] ])
		ifTrue: [ ^ TesseraTrustRefused new signal: 'a rotation that raises the floor, and waits for the machines in reach' ].
	^ records rotate: aRequest
]

{ #category : #initialization }
TesseraIssuerDesk >> setTrust: aTrust records: someRecords master: aSecretName [
	trust := aTrust.
	records := someRecords.
	masterName := aSecretName
]

{ #category : #answering }
TesseraIssuerDesk >> holdingRises: aBlock [
	"Before a rotation that every check passed is made, aBlock is given its machine and answers whether it must wait (§6.5.3, 'The size of a floor statement'); none waits unless told."
	holding := aBlock
]
