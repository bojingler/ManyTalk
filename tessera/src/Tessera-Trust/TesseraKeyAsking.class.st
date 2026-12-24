"I am the machine's side of one connection on which it asks the issuer to certify a key (TESSERA §6.5.3, 'Enrollment' and 'Key rotation'; edition 16 R9.5, R9.6), apart from the socket: one request, one answer, and nothing else. I am made once the carrier's handshake is done, for a machine as provisioning left it (TesseraMachineTrust, with the provisioning number and the name of the enrollment secret) and the machine that acts as the identity authority, whose name configuration gives with its address.

enroll: answers the request to certify the key pair of a name, rotateFrom:to:order: the request to replace one by another on a rotation order; both have the length before them. receive: judges the answer in R9.5's order — the context, the issuer under the trust root, the floor, the issuer's machine and its proof over this connection, then the credential issued — and installs the credential, answering the name of the key it is over: after a rotation that name says which key the issuer's record holds, and the other pair is to be destroyed. TesseraTrustRefused on any failure: no credential is installed then, though a newer floor that verified is, and the machine keeps its keys and asks again on a new connection. No answer is the same as one refused; a machine learns nothing from it.

On a connection I take the place of an opening (TesseraChannelLink ask:with:at:): toEnroll: or toRotateFrom:to:order: tells me what message is to ask, side is the initiator's, and channel is nil for ever."
Class {
	#name : #TesseraKeyAsking,
	#superclass : #IdentityObject,
	#instVars : [ 'trust', 'provisioning', 'secretName', 'authority', 'exporter', 'context', 'keyNames', 'wish', 'certified' ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraKeyAsking class >> for: aTrust provisioning: aNumber secret: aSecretName at: aMachineId exporter: aBlock [
	"The machine of aTrust, provisioned under aNumber with the secret named aSecretName, asks aMachineId as the identity authority of its lineage. aBlock answers the carrier's exporter for a context."
	^ self new setTrust: aTrust provisioning: aNumber secret: aSecretName at: aMachineId exporter: aBlock
]

{ #category : #private }
TesseraKeyAsking >> binding [
	^ exporter value: context exporterContext
]

{ #category : #asking }
TesseraKeyAsking >> enroll: aKeyName [
	"The enrollment request over the key pair named aKeyName (R9.5, 'Request')."
	| request |
	request := TesseraEnrollment of: (TesseraTrustRecords
		enrollmentSuite: trust suite suiteNumber
		deployment: trust deployment
		lineage: trust lineage
		machine: trust machineId
		provisioning: provisioning
		publicKey: (trust suite publicKeyOf: aKeyName)
		binding: self binding).
	keyNames := { aKeyName }.
	^ self messageOf: request signed: (request signatureWith: trust suite key: aKeyName)
]

{ #category : #private }
TesseraKeyAsking >> messageOf: aRequest signed: aSignature [
	| body |
	body := TesseraTce encode: { context bytes. aRequest tbs. aSignature. trust suite codeOf: aRequest tbs secret: secretName }.
	^ (TesseraTrustRecords openingPrefixOf: body size) , body
]

{ #category : #private }
TesseraKeyAsking >> partsOf: someBytes [
	| parts |
	someBytes size > TesseraProfile openingBound ifTrue: [ ^ TesseraTrustRefused new signal: 'an answer over the opening bound' ].
	parts := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(parts isArray and: [ parts size = 6 ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: no answer to a request to certify a key' ].
	^ parts
]

{ #category : #asking }
TesseraKeyAsking >> receive: someBytes [
	"Judge the issuer's answer, someBytes without the length before it, and install the credential it issues; answer the name of the key that it is over. TesseraTrustRefused on any failure, and the caller closes the connection."
	| parts issuer its issued name |
	keyNames isNil ifTrue: [ ^ TesseraTrustRefused new signal: 'an answer to nothing' ].
	parts := self partsOf: someBytes.
	(parts at: 3) = context bytes ifFalse: [ ^ TesseraTrustRefused new signal: 'another context than the one sent' ].
	issuer := trust issuerFrom: (TesseraTce encode: (parts at: 2)).
	trust meetFloor: (TesseraTce encode: (parts at: 5)) issuer: issuer.
	its := trust judge: (TesseraTce encode: (parts at: 1)) issuer: issuer.
	its machineId = authority ifFalse: [ ^ TesseraTrustRefused new signal: 'a credential of another machine than the context names' ].
	(its hasRoleKind: 2 scope: nil) ifFalse: [ ^ TesseraTrustRefused new signal: 'a machine that is no identity authority' ].
	(TesseraChannelProof fromSigned: (TesseraTce encode: (parts at: 4)))
		verifiedWith: trust suite
		side: 1
		binding: self binding
		credential: its
		peer: nil.
	issued := TesseraCredential fromSigned: (TesseraTce encode: (parts at: 6)).
	name := keyNames detect: [ :each | (trust suite publicKeyOf: each) = issued publicKey ] ifNone: [ nil ].
	name isNil ifTrue: [ ^ TesseraTrustRefused new signal: 'a credential over a key that was not asked for' ].
	trust installIssuer: issuer signed credential: issued signed key: name.
	keyNames := nil.
	certified := name.
	^ name
]

{ #category : #asking }
TesseraKeyAsking >> rotateFrom: aKeyName to: anotherKeyName order: anOrder [
	"The request to replace the certified key, of the pair named aKeyName, by that of the pair named anotherKeyName, which the machine stored before it first asks, on the order of that identifier (R9.6, 'Request')."
	| request |
	request := TesseraRotation of: (TesseraTrustRecords
		rotationSuite: trust suite suiteNumber
		deployment: trust deployment
		lineage: trust lineage
		machine: trust machineId
		provisioning: provisioning
		oldKey: (trust suite publicKeyOf: aKeyName)
		newKey: (trust suite publicKeyOf: anotherKeyName)
		order: anOrder
		binding: self binding).
	keyNames := { aKeyName. anotherKeyName }.
	^ self messageOf: request signed: (keyNames collect: [ :each | request signatureWith: trust suite key: each ])
]

{ #category : #initialization }
TesseraKeyAsking >> setTrust: aTrust provisioning: aNumber secret: aSecretName at: aMachineId exporter: aBlock [
	trust := aTrust.
	provisioning := aNumber.
	secretName := aSecretName.
	authority := aMachineId.
	exporter := aBlock.
	context := TesseraChannelContext of: (TesseraTrustRecords
		channelContextSuite: trust suite suiteNumber
		profile: TesseraProfile channelProfile
		deployment: trust deployment
		lineage: trust lineage
		initiator: { trust machineId. TesseraTrustRecords enrollee }
		responder: { aMachineId. TesseraTrustRecords identityAuthority })
]

{ #category : #asking }
TesseraKeyAsking >> toEnroll: aKeyName [
	"What message is to answer: the request to certify the key pair named aKeyName."
	wish := [ self enroll: aKeyName ]
]

{ #category : #opening }
TesseraKeyAsking >> message [
	"The request I was told to make (toEnroll:, toRotateFrom:to:order:), with its length, once the carrier's handshake is done: what the initiator of a connection sends first, as an opening does (TesseraOpening message)."
	^ wish value
]

{ #category : #opening }
TesseraKeyAsking >> side [
	"The asking machine makes the connection: side 0, as an initiator's (TesseraOpening side)."
	^ 0
]

{ #category : #opening }
TesseraKeyAsking >> channel [
	"None, ever: a connection on which a key is asked for opens no channel (§6.5.3, 'What enrollment does not open')."
	^ nil
]

{ #category : #opening }
TesseraKeyAsking >> context [
	"The context of the connection, which names whom I ask."
	^ context
]

{ #category : #opening }
TesseraKeyAsking >> certifiedKeyName [
	"The name of the key pair that the credential I installed is over, or nil while none came."
	^ certified
]

{ #category : #asking }
TesseraKeyAsking >> toRotateFrom: aKeyName to: anotherKeyName order: anOrder [
	"What message is to answer: the request to replace the pair named aKeyName by the other on that order (rotateFrom:to:order:)."
	wish := [ self rotateFrom: aKeyName to: anotherKeyName order: anOrder ]
]
