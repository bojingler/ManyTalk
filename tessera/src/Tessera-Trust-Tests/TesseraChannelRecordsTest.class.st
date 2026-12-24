"The records of secure channels, enrollment and key rotation against edition 16, R9.4 to R9.6 (TM7's slice 7b): TS-CHCTX-01 and -02 with the digests that are the exporter's contexts, TS-CHPROOF-01 to -03, TS-ESEC-01 and -02 with the secrets derived from the test master, TS-ENROLL-01 and TS-ROTATE-01 with their codes under those secrets, TS-MCRED-05 and -06 and TS-FLOOR-02, which answer them, and TS-OPENLEN-01 and -02; and the port's own context vectors of edition MT-3, which name the profile version MT-P0-1-v6. The codes and the secrets are computed here from SHA-384 by RFC 2104 and RFC 5869 (hmac:of:, secretFor:), apart from the runtime's primitives, which TM7's slice 7a brings. Besides: a proof verified and refused, a request that speaks for its connection and one that does not, and malformed records of each kind."
Class {
	#name : #TesseraChannelRecordsTest,
	#superclass : #TestCase,
	#category : 'Tessera-Trust-Tests'
}

{ #category : #fixtures }
TesseraChannelRecordsTest >> authority [
	^ self credentialOf: 'authority-1' role: TesseraTrustRecords identityAuthority key: 16r5A
]

{ #category : #helpers }
TesseraChannelRecordsTest >> bytes: aHexString [
	^ TesseraTce bytesFromHex: aHexString
]

{ #category : #fixtures }
TesseraChannelRecordsTest >> channelUnder: aProfileVersion [
	"TS-CHCTX-01's context under aProfileVersion: node-1 opens a channel to node-2, both replicas of group 3."
	^ TesseraTrustRecords
		channelContextSuite: 1
		profile: aProfileVersion
		deployment: self deployment
		lineage: 1
		initiator: { 'node-1' utf8Encoded. TesseraTrustRecords replicaOfGroup: 3 }
		responder: { 'node-2' utf8Encoded. TesseraTrustRecords replicaOfGroup: 3 }
]

{ #category : #fixtures }
TesseraChannelRecordsTest >> credentialOf: aMachine role: aRole key: aByte [
	^ TesseraCredential fromSigned: (self suite
		signRecord: (TesseraTrustRecords machineCredentialSuite: 1 deployment: self deployment lineage: 1 epoch: 4 machine: aMachine utf8Encoded roles: { aRole } publicKey: (self key: aByte))
		key: TesseraTrustSuite issuerKeyName)
]

{ #category : #fixtures }
TesseraChannelRecordsTest >> deployment [
	^ 'deployment-1' utf8Encoded
]

{ #category : #fixtures }
TesseraChannelRecordsTest >> enroll01 [
	^ TesseraTrustRecords enrollmentSuite: 1 deployment: self deployment lineage: 1 machine: 'node-3' utf8Encoded provisioning: 1 publicKey: (self key: 16r3C) binding: (self from: 16r30 size: 48)
]

{ #category : #fixtures }
TesseraChannelRecordsTest >> enrollmentSecretInfo: aProvisioning [
	^ TesseraTrustRecords enrollmentSecretSuite: 1 deployment: self deployment lineage: 1 machine: 'node-3' utf8Encoded provisioning: aProvisioning
]

{ #category : #fixtures }
TesseraChannelRecordsTest >> enrollmentUnder: aProfileVersion [
	"TS-CHCTX-02's context under aProfileVersion: node-3 enrolls at authority-1."
	^ TesseraTrustRecords
		channelContextSuite: 1
		profile: aProfileVersion
		deployment: self deployment
		lineage: 1
		initiator: { 'node-3' utf8Encoded. TesseraTrustRecords enrollee }
		responder: { 'authority-1' utf8Encoded. TesseraTrustRecords identityAuthority }
]

{ #category : #helpers }
TesseraChannelRecordsTest >> from: aFirst size: aSize [
	"The bytes aFirst, aFirst + 1 and so on, aSize of them: the vectors' example exporter values, order and master."
	| buffer |
	buffer := ByteBuffer new: aSize.
	1 to: aSize do: [ :i | buffer at: i put: aFirst + i - 1 ].
	^ buffer asByteArray
]

{ #category : #helpers }
TesseraChannelRecordsTest >> hexOf: aByteArray [
	^ TesseraTce hexOf: aByteArray
]

{ #category : #helpers }
TesseraChannelRecordsTest >> hmac: aKey of: aMessage [
	"HMAC with SHA-384 (RFC 2104), aKey no longer than the block of 128 bytes."
	| inner outer digest |
	inner := ByteBuffer new: 128 + aMessage size.
	outer := ByteBuffer new: 128 + 48.
	1 to: 128 do: [ :i | | byte |
		byte := i <= aKey size ifTrue: [ aKey at: i ] ifFalse: [ 0 ].
		inner at: i put: (byte bitXor: 16r36).
		outer at: i put: (byte bitXor: 16r5C) ].
	1 to: aMessage size do: [ :i | inner at: 128 + i put: (aMessage at: i) ].
	digest := TesseraSha384 digestOf: inner asByteArray.
	1 to: 48 do: [ :i | outer at: 128 + i put: (digest at: i) ].
	^ TesseraSha384 digestOf: outer asByteArray
]

{ #category : #helpers }
TesseraChannelRecordsTest >> key: aByte [
	"A public key of the vectors: 32 placeholder bytes."
	| buffer |
	buffer := ByteBuffer new: 32.
	1 to: 32 do: [ :i | buffer at: i put: aByte ].
	^ buffer asByteArray
]

{ #category : #fixtures }
TesseraChannelRecordsTest >> node1 [
	^ self credentialOf: 'node-1' role: (TesseraTrustRecords replicaOfGroup: 3) key: 16r5A
]

{ #category : #fixtures }
TesseraChannelRecordsTest >> node2 [
	^ self credentialOf: 'node-2' role: (TesseraTrustRecords replicaOfGroup: 3) key: 16r5A
]

{ #category : #fixtures }
TesseraChannelRecordsTest >> rotate01 [
	^ TesseraTrustRecords rotationSuite: 1 deployment: self deployment lineage: 1 machine: 'node-3' utf8Encoded provisioning: 1 oldKey: (self key: 16r3C) newKey: (self key: 16rC3) order: (self from: 16r20 size: 16) binding: (self from: 16r60 size: 48)
]

{ #category : #helpers }
TesseraChannelRecordsTest >> secretFor: aProvisioning [
	"node-3's enrollment secret under aProvisioning and the vectors' test master (R9.5): HKDF-Expand(HKDF-Extract(salt, master), TCE(ESEC), 48), whose one block is HMAC(PRK, info and the byte 1) (RFC 5869)."
	| pseudorandomKey |
	pseudorandomKey := self hmac: TesseraTrustRecords enrollmentSecretSalt utf8Encoded of: (self from: 16r40 size: 48).
	^ self hmac: pseudorandomKey of: (TesseraTce encode: (self enrollmentSecretInfo: aProvisioning)) , #[1]
]

{ #category : #fixtures }
TesseraChannelRecordsTest >> suite [
	^ TesseraOpenSuite open
]

{ #category : #tests }
TesseraChannelRecordsTest >> testTheContextsOfEdition16 [
	"TS-CHCTX-01 and TS-CHCTX-02, and their digests, the contexts of the exporter."
	| channel enrollment |
	channel := TesseraChannelContext of: (self channelUnder: 'P0-default-22').
	self assert: (self hexOf: channel bytes) equals: '87182d014d50302d64656661756c742d32324c6465706c6f796d656e742d310182466e6f64652d3182010382466e6f64652d32820103'.
	self assert: (self hexOf: channel exporterContext) equals: '6d12bac94497f9273e3555966363d808bc440e2f66c70669463be40615d58703e4e14cb69a9a0417fa72fa99fae9e861'.
	enrollment := TesseraChannelContext of: (self enrollmentUnder: 'P0-default-22').
	self assert: (self hexOf: enrollment bytes) equals: '87182d014d50302d64656661756c742d32324c6465706c6f796d656e742d310182466e6f64652d338208f6824b617574686f726974792d318202f6'.
	self assert: (self hexOf: enrollment exporterContext) equals: 'd804eb25a25834852b479e12657c10c6da9ce2051be547fa52160fda9c5e47f7c5149996f603f76b6b1601d7ca4fc999'.
	self assert: TesseraTrustRecords exporterLabel equals: 'EXPORTER-TESSERA-TS1-channel'.
	self assert: TesseraTrustRecords exporterLength equals: 48
]

{ #category : #tests }
TesseraChannelRecordsTest >> testTheContextsOfThePortsEdition [
	"CHCTX-MT-01 and CHCTX-MT-02 of edition MT-3 (tessera/docs/edition.md, section 6): the contexts of TS-CHCTX-01 and -02 under the port's own profile version."
	| channel enrollment |
	channel := TesseraChannelContext of: (self channelUnder: TesseraProfile channelProfile).
	self assert: channel profile equals: 'MT-P0-1-v6'.
	self assert: (self hexOf: channel bytes) equals: '87182d014a4d542d50302d312d76364c6465706c6f796d656e742d310182466e6f64652d3182010382466e6f64652d32820103'.
	self assert: (self hexOf: channel exporterContext) equals: '7a2b10660c1b173a31a80faced7f058e2b21b1c72bf17b262cc28998ec0f1c33d5ef48c089a2b6c5bf36031a52bac1ff'.
	enrollment := TesseraChannelContext of: (self enrollmentUnder: TesseraProfile channelProfile).
	self assert: (self hexOf: enrollment bytes) equals: '87182d014a4d542d50302d312d76364c6465706c6f796d656e742d310182466e6f64652d338208f6824b617574686f726974792d318202f6'.
	self assert: (self hexOf: enrollment exporterContext) equals: '470b291bdc4047ad13a6c0c330070127f989b00345b3fd9f9762551d82f443131ca18055b6ce70d3b86d3738c84b8599'
]

{ #category : #tests }
TesseraChannelRecordsTest >> testAContextAnswersItsParts [
	| context enrollment |
	context := TesseraChannelContext fromBytes: (TesseraTce encode: (self channelUnder: 'P0-default-22')).
	self assert: context suiteNumber equals: 1.
	self assert: context profile equals: 'P0-default-22'.
	self assert: context deployment = self deployment.
	self assert: context lineage equals: 1.
	self assert: context initiator utf8Decoded equals: 'node-1'.
	self assert: context initiatorRole = { 1. 3 }.
	self assert: context responder utf8Decoded equals: 'node-2'.
	self assert: context responderRole = { 1. 3 }.
	self deny: context isEnrollment.
	enrollment := TesseraChannelContext of: (self enrollmentUnder: 'P0-default-22').
	self assert: enrollment isEnrollment.
	self assert: enrollment responderRole = { 2. nil }
]

{ #category : #tests }
TesseraChannelRecordsTest >> testAMalformedContextIsRefused [
	"R9.4, R9.5: no context, trailing bytes, a role that is none, an enrollee that answers, an enrollee at a machine that is no identity authority, and an enrollee with a scope."
	| node replica enrollee authority |
	node := 'node-1' utf8Encoded.
	replica := TesseraTrustRecords replicaOfGroup: 3.
	enrollee := TesseraTrustRecords enrollee.
	authority := TesseraTrustRecords identityAuthority.
	self should: [ TesseraChannelContext fromBytes: #[1 2 3] ] raise: TesseraTrustRefused.
	self should: [ TesseraChannelContext fromBytes: nil ] raise: TesseraTrustRefused.
	self should: [ TesseraChannelContext fromBytes: (TesseraTce encode: (self channelUnder: 'P0-default-22')) , #[0] ] raise: TesseraTrustRefused.
	self should: [ TesseraChannelContext of: { 45. 1. self deployment. self deployment. 1. { node. replica } } ] raise: TesseraTrustRefused.
	{ { { 1. nil }. replica }. { { 9. nil }. replica }. { replica. enrollee }. { enrollee. enrollee }. { enrollee. replica }. { { 8. 3 }. authority } } do: [ :each |
		self
			should: [ TesseraChannelContext of: (TesseraTrustRecords channelContextSuite: 1 profile: 'P0-default-22' deployment: self deployment lineage: 1 initiator: { node. each first } responder: { node. each last }) ]
			raise: TesseraTrustRefused ]
]

{ #category : #tests }
TesseraChannelRecordsTest >> testTheProofsOfEdition16 [
	"TS-CHPROOF-01, -02 and -03."
	| binding |
	binding := self from: 0 size: 48.
	self
		assert: (self hexOf: (TesseraTce encode: (TesseraTrustRecords channelProofSide: 0 binding: binding own: self node1 identity peer: self node2 identity)))
		equals: '85182e005830000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f58309a372bb81501024fe6fff2bbaf83ac63535203b066a9011652e74a5d00f14928b3d0dfb2881c0cd979ed8f40b7eeedf0583087ed43bbcfc48bb0f7f076b350a58a0ac43f5357323d0dd86017f31ea5cb7330222f98ae8566cafc1de50dd1b0a4304a'.
	self
		assert: (self hexOf: (TesseraTce encode: (TesseraTrustRecords channelProofSide: 1 binding: binding own: self node2 identity peer: self node1 identity)))
		equals: '85182e015830000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f583087ed43bbcfc48bb0f7f076b350a58a0ac43f5357323d0dd86017f31ea5cb7330222f98ae8566cafc1de50dd1b0a4304a58309a372bb81501024fe6fff2bbaf83ac63535203b066a9011652e74a5d00f14928b3d0dfb2881c0cd979ed8f40b7eeedf0'.
	self
		assert: (self hexOf: (TesseraTce encode: (TesseraTrustRecords channelProofSide: 1 binding: (self from: 16r30 size: 48) own: self authority identity peer: nil)))
		equals: '85182e015830303132333435363738393a3b3c3d3e3f404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f5830dc8fecbe5034dd164f61e2abd89acc96783ed217bbeae4b647f02f323667369bcde993d3ed36576c969f941887b5c150f6'
]

{ #category : #tests }
TesseraChannelRecordsTest >> testAProofIsVerifiedForItsConnection [
	"R9.4, 'Proof': a proof serves the side that made it, on the connection it is bound to, under the credential presented, towards the credential it was presented; and its signature must verify."
	| binding node1 peer proof |
	binding := self from: 0 size: 48.
	node1 := self node1.
	peer := self node2 identity.
	proof := TesseraChannelProof fromSigned: (self suite signRecord: (TesseraTrustRecords channelProofSide: 0 binding: binding own: node1 identity peer: peer) key: 'node-1').
	self assert: (proof verifiedWith: self suite side: 0 binding: binding credential: node1 peer: peer) = proof.
	{ { 1. binding. node1. peer }. { 0. (self from: 1 size: 48). node1. peer }. { 0. binding. self node2. peer }. { 0. binding. node1. node1 identity }. { 0. binding. node1. nil } } do: [ :each |
		self
			should: [ proof verifiedWith: self suite side: (each at: 1) binding: (each at: 2) credential: (each at: 3) peer: (each at: 4) ]
			raise: TesseraTrustRefused ].
	self
		should: [ proof verifiedWith: (self suite refusing: node1 publicKey) side: 0 binding: binding credential: node1 peer: peer ]
		raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraChannelRecordsTest >> testAMalformedProofIsRefused [
	"A third side, a binding or a credential of another length, a peer's credential that is no identity, an element missing, a signed text that is no record. A proof may name no credential of its peer (nil); the side that receives it judges whether it had to."
	| binding identity |
	binding := self from: 0 size: 48.
	identity := self node1 identity.
	{ { 46. 2. binding. identity. identity }. { 46. 0. (self from: 0 size: 32). identity. identity }. { 46. 0. binding. #[1]. identity }. { 46. 0. binding. identity. #[1] }. { 46. 0. binding. identity } } do: [ :each |
		self should: [ TesseraChannelProof fromSigned: (self suite signRecord: each key: 'node-1') ] raise: TesseraTrustRefused ].
	self should: [ TesseraChannelProof fromSigned: (TesseraTrustRecords signed: #[255 1 2] signature: #[]) ] raise: TesseraTrustRefused.
	self assert: (TesseraChannelProof fromSigned: (self suite signRecord: { 46. 1. binding. identity. nil } key: 'node-1')) peerCredential isNil
]

{ #category : #tests }
TesseraChannelRecordsTest >> testTheEnrollmentSecretsOfEdition16 [
	"TS-ESEC-01 and -02: the info of the secret, and the secret that HKDF derives from it, unrelated for another provisioning number."
	self assert: (self hexOf: (TesseraTce encode: (self enrollmentSecretInfo: 1))) equals: '861830014c6465706c6f796d656e742d3101466e6f64652d3301'.
	self assert: (self hexOf: (self secretFor: 1)) equals: '2d9ffdffbb8a03c006b8e280cf1cee271b2c7e3e3878f1f6fbf5521fdec050f57b6475c7109521ea03c60f816b769b48'.
	self assert: (self hexOf: (TesseraTce encode: (self enrollmentSecretInfo: 2))) equals: '861830014c6465706c6f796d656e742d3101466e6f64652d3302'.
	self assert: (self hexOf: (self secretFor: 2)) equals: '26ddff42302e7440d53e6f0e70df757a712b559fb1718350ad655c938fa96bb1bffc8de935573dcf5121d6acdbdf24fe'
]

{ #category : #tests }
TesseraChannelRecordsTest >> testTheEnrollmentOfEdition16 [
	"TS-ENROLL-01 with its code, and TS-MCRED-05, the credential issued on it."
	| request |
	request := TesseraEnrollment of: self enroll01.
	self assert: (self hexOf: request tbs) equals: '88182f014c6465706c6f796d656e742d3101466e6f64652d330158203c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c5830303132333435363738393a3b3c3d3e3f404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f'.
	self assert: (self hexOf: (self hmac: (self secretFor: 1) of: request tbs)) equals: '8b41b40c52354b7ea8b3a85c512772efafa1477db6e5cdac13ac68cd0e09b1c52d8a430b53e8260a2d9f7058b031a69f'.
	self assert: (self hexOf: (self credentialOf: 'node-3' role: (TesseraTrustRecords replicaOfGroup: 3) key: 16r3C) identity) equals: '42df9724176a0cebcb2e4dda2389ea8f4b2a2197851e273087523ce32970cf1bb3ff347dfe7511520656209f1fa2cf1e'.
	self assert: (TesseraTrustRecords contextOfType: 47) equals: 'TESSERA-TS1:enroll'
]

{ #category : #tests }
TesseraChannelRecordsTest >> testTheRotationOfEdition16 [
	"TS-ROTATE-01 with its code, TS-MCRED-06, the credential issued on it, and TS-FLOOR-02, the floor of the transition: TS-FLOOR-01's with TS-MCRED-05 added."
	| request replaced revoked floor |
	request := TesseraRotation of: self rotate01.
	self assert: (self hexOf: request tbs) equals: '8a1831014c6465706c6f796d656e742d3101466e6f64652d330158203c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c5820c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c350202122232425262728292a2b2c2d2e2f5830606162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f'.
	self assert: (self hexOf: (self hmac: (self secretFor: 1) of: request tbs)) equals: '1038eeb8b03759b62c31b06263a728752327809d32db154039fdbff15abe70057bee1e0da7299bd594deab8bb1513600'.
	self assert: (self hexOf: (self credentialOf: 'node-3' role: (TesseraTrustRecords replicaOfGroup: 3) key: 16rC3) identity) equals: '85254692abc9076c0a99414838ae75d6029896bb0b5ffd9d269a4e15d97689ef54db2c5c85eec97f25547dc35441fc66'.
	self assert: (TesseraTrustRecords contextOfType: 49) equals: 'TESSERA-TS1:rotate'.
	replaced := (self credentialOf: 'node-3' role: (TesseraTrustRecords replicaOfGroup: 3) key: 16r3C) identity.
	revoked := { self node2 identity. replaced }.
	floor := TesseraTrustRecords floorSuite: 1 deployment: self deployment lineage: 1 sequence: 13 epoch: 3 revoked: revoked retiredSuites: #().
	self assert: (self hexOf: (TesseraTce encode: floor)) equals: '88182b014c6465706c6f796d656e742d31010d0382583042df9724176a0cebcb2e4dda2389ea8f4b2a2197851e273087523ce32970cf1bb3ff347dfe7511520656209f1fa2cf1e583087ed43bbcfc48bb0f7f076b350a58a0ac43f5357323d0dd86017f31ea5cb7330222f98ae8566cafc1de50dd1b0a4304a80'
]

{ #category : #tests }
TesseraChannelRecordsTest >> testARequestIsToldByItsType [
	"R9.5, 'Telling the openings apart': 47 is an enrollment and 49 a rotation, and any other record is refused, as a malformed one of either is: a provisioning number of 0, no key, an order or a binding of another length."
	| enrollment rotation broken |
	enrollment := TesseraKeyRequest fromBytes: (TesseraTce encode: self enroll01).
	self assert: enrollment = (TesseraEnrollment of: self enroll01).
	self assert: enrollment publicKey = (self key: 16r3C).
	self assert: enrollment provisioning equals: 1.
	self assert: enrollment machineId utf8Decoded equals: 'node-3'.
	rotation := TesseraKeyRequest fromBytes: (TesseraTce encode: self rotate01).
	self assert: rotation = (TesseraRotation of: self rotate01).
	self assert: rotation oldPublicKey = (self key: 16r3C).
	self assert: rotation newPublicKey = (self key: 16rC3).
	self assert: rotation order = (self from: 16r20 size: 16).
	self assert: rotation binding = (self from: 16r60 size: 48).
	broken := [ :aStructure :anIndex :aValue | TesseraTce encode: (aStructure copy at: anIndex put: aValue; yourself) ].
	{ #[1 2]. nil. TesseraTce encode: #(). TesseraTce encode: (self enrollmentSecretInfo: 1).
		broken value: self enroll01 value: 6 value: 0.
		broken value: self enroll01 value: 7 value: #[].
		broken value: self enroll01 value: 8 value: #[1].
		broken value: self rotate01 value: 9 value: #[1].
		broken value: self rotate01 value: 1 value: 47.
		broken value: self enroll01 value: 1 value: 49 } do: [ :each |
			self should: [ TesseraKeyRequest fromBytes: each ] raise: TesseraTrustRefused ]
]

{ #category : #tests }
TesseraChannelRecordsTest >> testARequestSpeaksForItsConnection [
	"Check 2 of R9.5 and of R9.6: the suite, deployment, lineage and machine of the request are the context's, and its binding is this connection's exporter. A secure channel's context serves no request. The key it names signs it, with the record's own context string."
	| context request binding |
	context := TesseraChannelContext of: (self enrollmentUnder: 'P0-default-22').
	request := TesseraEnrollment of: self enroll01.
	binding := self from: 16r30 size: 48.
	self assert: (request speaksFor: context binding: binding).
	self assert: ((TesseraRotation of: self rotate01) speaksFor: context binding: (self from: 16r60 size: 48)).
	self deny: (request speaksFor: context binding: (self from: 16r60 size: 48)).
	self deny: (request speaksFor: (TesseraChannelContext of: (self channelUnder: 'P0-default-22')) binding: binding).
	{ { 2. 2 }. { 3. 'deployment-2' utf8Encoded }. { 4. 2 }. { 5. 'node-1' utf8Encoded } } do: [ :each |
		self deny: ((TesseraEnrollment of: (self enroll01 copy at: each first put: each last; yourself)) speaksFor: context binding: binding) ].
	self assert: (request isSignature: (request signatureWith: self suite key: 'node-3') with: self suite by: request publicKey).
	self deny: (request isSignature: #[1 2 3] with: self suite by: request publicKey)
]

{ #category : #tests }
TesseraChannelRecordsTest >> testTheOpeningLengths [
	"TS-OPENLEN-01 at the opening bound, which is read, and TS-OPENLEN-02 one byte over it, on which the side closes; and that no side sends one over the bound (R9.4, 'Opening bound')."
	self assert: TesseraProfile openingBound equals: 131072.
	self assert: (self hexOf: (TesseraTrustRecords openingPrefixOf: 131072)) equals: '00020000'.
	self assert: (TesseraTrustRecords openingLengthOf: (self bytes: '00020000')) equals: 131072.
	self should: [ TesseraTrustRecords openingLengthOf: (self bytes: '00020001') ] raise: TesseraTrustRefused.
	self should: [ TesseraTrustRecords openingLengthOf: (self bytes: 'ffffffff') ] raise: TesseraTrustRefused.
	self should: [ TesseraTrustRecords openingLengthOf: #[0 1 2] ] raise: TesseraTrustRefused.
	self should: [ TesseraTrustRecords openingPrefixOf: 131073 ] raise: TesseraTrustRefused.
	self assert: (TesseraTrustRecords openingLengthOf: (TesseraTrustRecords openingPrefixOf: 66051)) equals: 66051
]
