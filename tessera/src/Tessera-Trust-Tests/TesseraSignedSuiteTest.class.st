"The trust suite TS-1 (TesseraSignedSuite; TESSERA §6.5.2, §7.10) with true keys, in the scratch directories that manytalk test grants a run: a deployment whose trust root, issuer and machines hold pairs of their own opens a channel; each kind of record takes its own scheme; a signature holds for its parts alone, and in both halves; the code of an enrollment is its machine's and its number's; a turn verifies and never signs; and what this machine lacks refuses nobody. An image without those directories, as the MCP server's, skips the cases."
Class {
	#name : #TesseraSignedSuiteTest,
	#superclass : #TesseraTrustTestCase,
	#instVars : [ 'signedIssuer' ],
	#category : 'Tessera-Trust-Tests'
}

{ #category : #helpers }
TesseraSignedSuiteTest >> bodyOf: aMessage [
	^ aMessage copyFrom: 5 to: aMessage size
]

{ #category : #helpers }
TesseraSignedSuiteTest >> changed: someBytes at: anIndex [
	"someBytes with one bit of the byte at anIndex changed."
	| buffer |
	buffer := someBytes asByteBuffer.
	buffer at: anIndex put: ((someBytes at: anIndex) bitXor: 1).
	^ buffer asByteArray
]

{ #category : #fixtures }
TesseraSignedSuiteTest >> issuerSignedBy: aRootName [
	"The issuer, signed once for a case: a root signature takes a quarter of a second, and two of one record differ."
	signedIssuer isNil ifTrue: [ signedIssuer := super issuerSignedBy: aRootName ].
	^ signedIssuer
]

{ #category : #fixtures }
TesseraSignedSuiteTest >> suite [
	^ TesseraSignedSuite new
]

{ #category : #tests }
TesseraSignedSuiteTest >> testACodeIsItsMachinesAndItsNumbers [
	"R9.5: the issuer derives the secret of a machine and a number from its master secret for each check, and the machine holds the derived one. A code for another number, another text, a cut one and no bytes are none."
	self withSecrets: #('master' 'node-1') do: [
		| info other text code |
		info := TesseraTce encode: (TesseraTrustRecords enrollmentSecretSuite: 1 deployment: self deployment lineage: 1 machine: 'node-1' utf8Encoded provisioning: 1).
		other := TesseraTce encode: (TesseraTrustRecords enrollmentSecretSuite: 1 deployment: self deployment lineage: 1 machine: 'node-1' utf8Encoded provisioning: 2).
		text := 'a request' utf8Encoded.
		SystemTrust generateSecret: 'master'.
		SystemTrust deriveSecret: 'node-1' from: 'master' info: info.
		code := self suite codeOf: text secret: 'node-1'.
		self assert: code size equals: 48.
		self assert: (self suite isCode: code of: text secret: 'master' info: info).
		self deny: (self suite isCode: code of: text secret: 'master' info: other).
		self deny: (self suite isCode: code of: #[1] secret: 'master' info: info).
		self deny: (self suite isCode: (self changed: code at: 48) of: text secret: 'master' info: info).
		{ code copyFrom: 1 to: 47. #[]. nil. 7 } do: [ :each | self deny: (self suite isCode: each of: text secret: 'master' info: info) ].
		self assert: (self unavailable: [ self suite codeOf: text secret: 'node-2' ]).
		self assert: (self unavailable: [ self suite isCode: code of: text secret: 'no-master' info: info ]) ]
]

{ #category : #tests }
TesseraSignedSuiteTest >> testASignatureHoldsForItsPartsAlone [
	"One bit of the record, of either half of the signature or of the key; another context; a cut signature; and what is no bytes at all."
	self withDeployment: #() do: [
		| signed tbs signature key |
		signed := self floor: 1 epoch: 1 revoked: #().
		tbs := (TesseraTrustRecords partsOfSigned: signed) first.
		signature := (TesseraTrustRecords partsOfSigned: signed) at: 2.
		key := SystemTrust publicKeyOf: 'issuer'.
		self assert: (self suite verify: signature of: tbs context: 'TESSERA-TS1:floor' publicKey: key).
		self deny: (self suite verify: signature of: (self changed: tbs at: 3) context: 'TESSERA-TS1:floor' publicKey: key).
		self deny: (self suite verify: signature of: tbs context: 'TESSERA-TS1:machine' publicKey: key).
		self deny: (self suite verify: signature of: tbs context: 'TESSERA-TS1:issuer' publicKey: key).
		#(1 3309 3310 3373) do: [ :each | self deny: (self suite verify: (self changed: signature at: each) of: tbs context: 'TESSERA-TS1:floor' publicKey: key) ].
		#(1 1952 1953 1984) do: [ :each | self deny: (self suite verify: signature of: tbs context: 'TESSERA-TS1:floor' publicKey: (self changed: key at: each)) ].
		{ signature copyFrom: 1 to: 3309. #[]. nil. 7. 'text'. { signature } } do: [ :each | self deny: (self suite verify: each of: tbs context: 'TESSERA-TS1:floor' publicKey: key) ].
		{ #[]. nil. 'text' } do: [ :each | self deny: (self suite verify: signature of: tbs context: 'TESSERA-TS1:floor' publicKey: each) ] ]
]

{ #category : #tests }
TesseraSignedSuiteTest >> testATurnVerifiesAndNeverSigns [
	"A home judges a statement in its turn, which runs in a transaction; an effect is refused there."
	self withDeployment: #() do: [
		| signed key |
		signed := self floor: 1 epoch: 1 revoked: #().
		key := SystemTrust publicKeyOf: 'issuer'.
		self assert: (Transaction atomic: [ (self suite recordOfSigned: signed publicKey: key) first ]) equals: 43.
		self should: [ Transaction atomic: [ self floor: 2 epoch: 1 revoked: #() ] ] raise: TransactionEffectError ]
]

{ #category : #tests }
TesseraSignedSuiteTest >> testEachKindOfRecordHasItsScheme [
	"The trust root signs issuers and nothing else, and the issuer's key signs no issuer: a pair of the other scheme is refused before anything of it leaves, and a signature of the other scheme verifies for nobody."
	self withDeployment: #('node-1') do: [
		| issuer credential parts |
		issuer := self issuerSignedBy: 'root'.
		credential := self credentialOf: 'node-1' roles: { self voter } epoch: 4 by: 'issuer'.
		self assert: ((TesseraTrustRecords partsOfSigned: issuer) at: 2) size equals: 16224.
		self assert: ((TesseraTrustRecords partsOfSigned: credential) at: 2) size equals: 3373.
		self suite recordOfSigned: issuer publicKey: (SystemTrust publicKeyOf: 'root').
		self suite recordOfSigned: credential publicKey: (SystemTrust publicKeyOf: 'issuer').
		self assert: (self unavailable: [ self credentialOf: 'node-1' roles: { self voter } epoch: 4 by: 'root' ]).
		self assert: (self unavailable: [ super issuerSignedBy: 'issuer' ]).
		parts := TesseraTrustRecords partsOfSigned: credential.
		self deny: (self suite verify: (SystemTrust sign: parts first context: 'TESSERA-TS1:machine' utf8Encoded with: 'root') of: parts first context: 'TESSERA-TS1:machine' publicKey: (SystemTrust publicKeyOf: 'root')) ]
]

{ #category : #tests }
TesseraSignedSuiteTest >> testTwoMachinesOpenAChannel [
	"A deployment with true keys: the root signs the issuer, the issuer two machines and the floor, and each machine proves its credential over the connection's binding; a third machine's opening on that connection, and one of another binding, are refused."
	self withDeployment: #('node-1' 'node-2') do: [
		| exporter other one two sent |
		exporter := [ :context | TesseraSha384 digestOf: 'one' utf8Encoded , context ].
		other := [ :context | TesseraSha384 digestOf: 'another' utf8Encoded , context ].
		one := TesseraOpening initiate: (self voterNamed: 'node-1') role: self voter to: 'node-2' utf8Encoded role: self voter exporter: exporter.
		two := TesseraOpening respond: (self voterNamed: 'node-2') admitting: [ :context | context initiatorRole = self voter ] exporter: exporter.
		sent := self bodyOf: one message.
		self should: [ (TesseraOpening respond: (self voterNamed: 'node-2') admitting: [ :context | true ] exporter: other) receive: sent ] raise: TesseraTrustRefused.
		two receive: sent.
		one receive: (self bodyOf: two message).
		self assert: one channel peer machineId equals: 'node-2' utf8Encoded.
		self assert: two channel peer machineId equals: 'node-1' utf8Encoded.
		self assert: two channel peer publicKey equals: (SystemTrust publicKeyOf: 'node-1').
		self assert: one channel context equals: two channel context ]
]

{ #category : #tests }
TesseraSignedSuiteTest >> testWhatThisMachineLacksRefusesNobody [
	"A key that is not there is this machine's failure, told apart from a refusal; verifying needs no key of this machine."
	self assert: (self unavailable: [ self suite publicKeyOf: 'nobody' ]).
	self assert: (self unavailable: [ self suite signRecord: (TesseraTrustRecords issuerSuite: 1 deployment: self deployment lineage: 1 publicKey: #[1]) key: 'nobody' ]).
	self deny: (self suite verify: (ByteArray new: 3373) of: #[1] context: 'TESSERA-TS1:floor' publicKey: (ByteArray new: 1984)).
	self assert: self suite equals: TesseraSignedSuite new.
	self assert: self suite suiteNumber equals: 1
]

{ #category : #helpers }
TesseraSignedSuiteTest >> unavailable: aBlock [
	"Whether aBlock ends in this machine's own failure, and in no refusal of a peer."
	^ [ aBlock value. false ] on: TesseraTrustUnavailable , TesseraTrustRefused do: [ :e | e return: e class == TesseraTrustUnavailable ]
]

{ #category : #helpers }
TesseraSignedSuiteTest >> withDeployment: someMachines do: aBlock [
	"Evaluate aBlock with new pairs of the trust root, the issuer and someMachines, and destroy them again whatever happens."
	| names |
	SystemTrust hasKeys ifFalse: [ ^ self skip: 'no directory of keys is granted (manytalk test grants a scratch one)' ].
	names := #('root' 'issuer') , someMachines.
	names do: [ :each | SystemTrust destroyKey: each ].
	^ [
		names do: [ :each | SystemTrust generateKey: each scheme: (each = 'root' ifTrue: [ #root ] ifFalse: [ #composite ]) ].
		aBlock value ] ensure: [ names do: [ :each | SystemTrust destroyKey: each ] ]
]

{ #category : #helpers }
TesseraSignedSuiteTest >> withSecrets: someNames do: aBlock [
	SystemTrust hasSecrets ifFalse: [ ^ self skip: 'no directory of secrets is granted (manytalk test grants a scratch one)' ].
	someNames do: [ :each | SystemTrust destroySecret: each ].
	^ [ aBlock value ] ensure: [ someNames do: [ :each | SystemTrust destroySecret: each ] ]
]
