"Tessera-Trust against edition 17 and under the open suite TS-0. The records: TS-ISSUER-01, TS-MCRED-01 to TS-MCRED-04 with their credential identities, TS-FLOOR-01, TS-STMT-01 to TS-STMT-04, their bytes as the vector file gives them (the public keys there are 32 placeholder bytes, and the vectors carry no signatures); malformed credentials and floors refused, and a floor with more revocations than the profile allows. The seam: a record signed and verified, a refused signer and a forged signature refused, a private key named and never given. Floors (§6.5.3): a revoked credential, an earlier epoch and a retired suite refused; the order by sequence alone; a floor that lowers the epoch or withdraws a revocation or a retired suite refused. Statements: verified into the verification record, which names the suite as well, and refused for a revoked signer, a missing role, a replica of another group, a signer of another lineage or deployment, and a credential listing the enrollee's role. The records of channels, enrollment and rotation are TesseraChannelRecordsTest's."
Class {
	#name : #TesseraTrustTest,
	#superclass : #TestCase,
	#category : 'Tessera-Trust-Tests'
}

{ #category : #fixtures }
TesseraTrustTest >> authority [
	^ self credentialRecordOf: 'authority-1' roles: { TesseraTrustRecords identityAuthority } epoch: 4
]

{ #category : #helpers }
TesseraTrustTest >> bytes: aHexString [
	^ TesseraTce bytesFromHex: aHexString
]

{ #category : #fixtures }
TesseraTrustTest >> certification [
	"TS-STMT-01: the authority certifies the sessions 1001 to 2000 closed."
	^ TesseraTrustRecords statementSuite: 1 deployment: self deployment lineage: 1 type: 3 signer: (self credential: self authority) identity subject: { nil. nil. nil } fence: #(2 2000) body: #(1001 2000)
]

{ #category : #fixtures }
TesseraTrustTest >> credential: aRecord [
	^ TesseraCredential fromSigned: (self sign: aRecord)
]

{ #category : #fixtures }
TesseraTrustTest >> credentialRecordOf: aMachine roles: someRoles epoch: anEpoch [
	^ TesseraTrustRecords machineCredentialSuite: 1 deployment: self deployment lineage: 1 epoch: anEpoch machine: aMachine utf8Encoded roles: someRoles publicKey: self machineKey
]

{ #category : #fixtures }
TesseraTrustTest >> deployment [
	^ 'deployment-1' utf8Encoded
]

{ #category : #fixtures }
TesseraTrustTest >> floor01 [
	^ TesseraTrustRecords floorSuite: 1 deployment: self deployment lineage: 1 sequence: 12 epoch: 3 revoked: { (self credential: self node2) identity } retiredSuites: #()
]

{ #category : #fixtures }
TesseraTrustTest >> floor: aRecord [
	^ TesseraFloor fromSigned: (self sign: aRecord)
]

{ #category : #helpers }
TesseraTrustTest >> hexOf: aStructure [
	^ TesseraTce hexOf: (TesseraTce encode: aStructure)
]

{ #category : #fixtures }
TesseraTrustTest >> issuerKey [
	^ self repeat: 16rA5
]

{ #category : #fixtures }
TesseraTrustTest >> machineKey [
	^ self repeat: 16r5A
]

{ #category : #fixtures }
TesseraTrustTest >> node1 [
	^ self credentialRecordOf: 'node-1' roles: { TesseraTrustRecords replicaOfGroup: 3 } epoch: 4
]

{ #category : #fixtures }
TesseraTrustTest >> node2 [
	^ self credentialRecordOf: 'node-2' roles: { TesseraTrustRecords replicaOfGroup: 3 } epoch: 4
]

{ #category : #fixtures }
TesseraTrustTest >> publisher [
	^ self credentialRecordOf: 'publisher-1' roles: { TesseraTrustRecords codePublisher } epoch: 4
]

{ #category : #helpers }
TesseraTrustTest >> repeat: aByte [
	| buffer |
	buffer := ByteBuffer new: 32.
	1 to: 32 do: [ :i | buffer at: i put: aByte ].
	^ buffer asByteArray
]

{ #category : #fixtures }
TesseraTrustTest >> stagedStatementFor: aGroup [
	"TS-STMT-03 for a supplier of group aGroup: node-1 signs staged objects and facts of home 7."
	| items |
	items := self bytes: '82830250000a000000000000000000000000000118fa840150000a000000000000000000000000000219012c5830cbe567c4a79aa027b42f40d0a1cbd16376ccf494f8725497f20853477b6f12ae6c07cc24285ae9f1b5c238f1d86b37fb'.
	^ TesseraTrustRecords statementSuite: 1 deployment: self deployment lineage: 1 type: 14 signer: (self credential: self node1) identity subject: { 1. 7. aGroup } fence: #(5 320) body: { 2. TesseraSha384 digestOf: items }
]

{ #category : #fixtures }
TesseraTrustTest >> suite [
	^ TesseraOpenSuite open
]

{ #category : #tests }
TesseraTrustTest >> testAStatementIsRefusedForItsSigner [
	| statement staged misplaced |
	statement := TesseraStatement fromSigned: (self sign: self certification).
	self
		should: [ statement verifiedWith: self suite signer: (self credential: self node1) floor: (self floor: self floor01) roleKind: 2 ]
		raise: TesseraTrustRefused.
	self
		should: [ statement verifiedWith: self suite signer: (self credential: self authority) floor: (self floorOf: 1 sequence: 14 epoch: 5 revoked: #() retired: #()) roleKind: 2 ]
		raise: TesseraTrustRefused.
	self
		should: [ statement verifiedWith: self suite signer: (self credential: self authority) floor: (self floor: self floor01) roleKind: 6 ]
		raise: TesseraTrustRefused.
	staged := TesseraStatement fromSigned: (self sign: (self stagedStatementFor: 3)).
	self assert: (staged verifiedWith: self suite signer: (self credential: self node1) floor: (self floor: self floor01) roleKind: 1) position equals: 320.
	misplaced := TesseraStatement fromSigned: (self sign: (self stagedStatementFor: 4)).
	self
		should: [ misplaced verifiedWith: self suite signer: (self credential: self node1) floor: (self floor: self floor01) roleKind: 1 ]
		raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraTrustTest >> testAStatementVerifiesIntoItsRecord [
	| statement record |
	statement := TesseraStatement fromSigned: (self sign: self certification).
	record := statement verifiedWith: self suite signer: (self credential: self authority) floor: (self floor: self floor01) roleKind: 2.
	self assert: record credential equals: (self credential: self authority) identity.
	self assert: record suiteNumber equals: 1.
	self assert: record epoch equals: 4.
	self assert: record lineage equals: 1.
	self assert: record position equals: 2000
]

{ #category : #tests }
TesseraTrustTest >> testAnEnrolleeIsNoCredential [
	self should: [ self credentialRecordOf: 'node-3' roles: #(#(8 nil)) epoch: 4 ] raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraTrustTest >> testTheCredentialsOfEdition17 [
	self assert: (self hexOf: (TesseraTrustRecords issuerSuite: 1 deployment: self deployment lineage: 1 publicKey: self issuerKey)) equals: '851829014c6465706c6f796d656e742d31015820a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5'.
	self assert: (self hexOf: self node1) equals: '88182a014c6465706c6f796d656e742d310104466e6f64652d318182010358205a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a'.
	self assert: (self hexOf: self authority) equals: '88182a014c6465706c6f796d656e742d3101044b617574686f726974792d31818202f658205a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a'.
	self assert: (TesseraTce hexOf: (self credential: self node1) identity) equals: '9a372bb81501024fe6fff2bbaf83ac63535203b066a9011652e74a5d00f14928b3d0dfb2881c0cd979ed8f40b7eeedf0'.
	self assert: (TesseraTce hexOf: (self credential: self node2) identity) equals: '87ed43bbcfc48bb0f7f076b350a58a0ac43f5357323d0dd86017f31ea5cb7330222f98ae8566cafc1de50dd1b0a4304a'.
	self assert: (TesseraTce hexOf: (self credential: self authority) identity) equals: 'dc8fecbe5034dd164f61e2abd89acc96783ed217bbeae4b647f02f323667369bcde993d3ed36576c969f941887b5c150'.
	self assert: (TesseraTce hexOf: (self credential: self publisher) identity) equals: '2dbd7c501cd9288a77c13fd19c1c2a349edb0551aa4f1a2c42a0305c147392bd4a01482fe65671f6a13d2d38e932c8b6'
]

{ #category : #tests }
TesseraTrustTest >> testTheFloorAndStatementsOfEdition17 [
	self assert: (self hexOf: self floor01) equals: '88182b014c6465706c6f796d656e742d31010c0381583087ed43bbcfc48bb0f7f076b350a58a0ac43f5357323d0dd86017f31ea5cb7330222f98ae8566cafc1de50dd1b0a4304a80'.
	self assert: (self hexOf: self certification) equals: '89182c014c6465706c6f796d656e742d3101035830dc8fecbe5034dd164f61e2abd89acc96783ed217bbeae4b647f02f323667369bcde993d3ed36576c969f941887b5c15083f6f6f682021907d0821903e91907d0'.
	self
		assert: (self hexOf: (TesseraTrustRecords statementSuite: 1 deployment: self deployment lineage: 1 type: 10 signer: (self credential: self publisher) identity subject: { 1. 7. nil } fence: #(5 314) body: (self bytes: 'eb4dbc67be5403cc6e145503eeab6a5229bd65c8408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa155')))
		equals: '89182c014c6465706c6f796d656e742d31010a58302dbd7c501cd9288a77c13fd19c1c2a349edb0551aa4f1a2c42a0305c147392bd4a01482fe65671f6a13d2d38e932c8b6830107f6820519013a5830eb4dbc67be5403cc6e145503eeab6a5229bd65c8408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa155'.
	self assert: (self hexOf: (self stagedStatementFor: 3)) equals: '89182c014c6465706c6f796d656e742d31010e58309a372bb81501024fe6fff2bbaf83ac63535203b066a9011652e74a5d00f14928b3d0dfb2881c0cd979ed8f40b7eeedf0830107038205190140820258302f321e5f04c009a53d2d5546da79204ead6498929feaceb123d0a7d956d2fc5192347715eb13726ff15e702fdac08044'.
	self
		assert: (self hexOf: (TesseraTrustRecords statementSuite: 1 deployment: self deployment lineage: 1 type: 13 signer: (self credential: self authority) identity subject: { nil. nil. 3 } fence: #(7 1) body: { 'node-1' utf8Encoded. self bytes: '101112131415161718191a1b1c1d1e1f'. 3600000 }))
		equals: '89182c014c6465706c6f796d656e742d31010d5830dc8fecbe5034dd164f61e2abd89acc96783ed217bbeae4b647f02f323667369bcde993d3ed36576c969f941887b5c15083f6f60382070183466e6f64652d3150101112131415161718191a1b1c1d1e1f1a0036ee80'
]

{ #category : #tests }
TesseraTrustTest >> testTheFloorRefuses [
	| floor |
	floor := self floor: self floor01.
	self assert: (floor refuses: (self credential: self node2)) description: 'node-2 is revoked'.
	self deny: (floor refuses: (self credential: self node1)) description: 'node-1 is at epoch 4, above the floor'.
	self assert: (floor refuses: (self credential: (self credentialRecordOf: 'node-1' roles: { TesseraTrustRecords replicaOfGroup: 3 } epoch: 2))) description: 'epoch 2 is below the floor'.
	self assert: ((self floorOf: 1 sequence: 13 epoch: 3 revoked: #() retired: #(1)) refuses: (self credential: self node1)) description: 'suite 1 is retired'.
	self assert: ((self floorOf: 2 sequence: 12 epoch: 3 revoked: #() retired: #()) refuses: (self credential: self node1)) description: 'lineage 2''s floor says nothing of a credential of lineage 1'
]

{ #category : #tests }
TesseraTrustTest >> testTheOpenSuiteSignsAndVerifies [
	| signed |
	signed := self sign: self node1.
	self assert: (TesseraTce encode: (self suite recordOfSigned: signed publicKey: self issuerKey)) = (TesseraTce encode: self node1).
	self should: [ (self suite refusing: self issuerKey) recordOfSigned: signed publicKey: self issuerKey ] raise: TesseraTrustRefused.
	self should: [ self suite recordOfSigned: (TesseraTrustRecords signed: (TesseraTce encode: self node1) signature: #[1 2 3]) publicKey: self issuerKey ] raise: TesseraTrustRefused.
	self assert: (self suite checksum: #[0]) = ((TesseraSha384 digestOf: #[0]) copyFrom: 1 to: 16)
]

{ #category : #helpers }
TesseraTrustTest >> sign: aRecord [
	"The signed object of aRecord; the open suite looks for no key under the name."
	^ self suite signRecord: aRecord key: 'a-key'
]

{ #category : #fixtures }
TesseraTrustTest >> floorOf: aLineage sequence: aSequence epoch: anEpoch revoked: someIdentities retired: someSuites [
	^ self floor: (TesseraTrustRecords floorSuite: 1 deployment: self deployment lineage: aLineage sequence: aSequence epoch: anEpoch revoked: someIdentities retiredSuites: someSuites)
]

{ #category : #tests }
TesseraTrustTest >> testAStatementSpeaksForItsSignersLineageAlone [
	"A statement that names the signer's credential, but another suite, deployment or lineage than that credential's, is refused though its signature verifies (§6.5.5, 'Form'; TM7's slice 7b)."
	| signer |
	signer := self credential: self authority.
	{ { 2. self deployment. 1 }. { 1. 'deployment-2' utf8Encoded. 1 }. { 1. self deployment. 2 } } do: [ :each | | statement |
		statement := TesseraStatement fromSigned: (self sign: (TesseraTrustRecords statementSuite: (each at: 1) deployment: (each at: 2) lineage: (each at: 3) type: 3 signer: signer identity subject: { nil. nil. nil } fence: #(2 2000) body: #(1001 2000))).
		self
			should: [ statement verifiedWith: self suite signer: signer floor: (self floor: self floor01) roleKind: 2 ]
			raise: TesseraTrustRefused ].
	self
		should: [ (TesseraStatement fromSigned: (self sign: self certification)) verifiedWith: self suite signer: signer floor: (self floorOf: 2 sequence: 12 epoch: 3 revoked: #() retired: #()) roleKind: 2 ]
		raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraTrustTest >> testAKeyIsNamedNeverGiven [
	"The seam takes the name of a private key; bytes, as a key would be, and no name are refused (TM7's slice 7b)."
	self should: [ self suite signRecord: self node1 key: self machineKey ] raise: TesseraTrustRefused.
	self should: [ self suite signRecord: self node1 key: #[] ] raise: TesseraTrustRefused.
	self should: [ self suite signRecord: self node1 key: '' ] raise: TesseraTrustRefused.
	self assert: (TesseraTrustSuite keyNameOfMachine: 'node-1' utf8Encoded) equals: 'node-1'
]

{ #category : #tests }
TesseraTrustTest >> testFloorsAreOrderedByTheirSequenceAlone [
	"§6.5.3: a machine keeps the statement of highest sequence and ignores one whose sequence is not higher, whatever its epoch, so that the order in which two arrive does not matter."
	| held later stale |
	held := self floor: self floor01.
	later := self floorOf: 1 sequence: 14 epoch: 3 revoked: held revoked retired: #().
	stale := self floorOf: 1 sequence: 13 epoch: 5 revoked: #() retired: #().
	self assert: (later supersedes: stale).
	self deny: (stale supersedes: later).
	self assert: ((stale replacing: held) replacing: later) = later.
	self assert: (later replacing: held) = later.
	self assert: (stale replacing: later) = later.
	self assert: (held replacing: held) = held.
	self assert: (held replacing: nil) = held
]

{ #category : #tests }
TesseraTrustTest >> testAFloorThatWithdrawsIsRefused [
	"§6.5.3, 'Epoch and floor'; §7.10, 'Floor': of a higher sequence, but of a lower epoch, without a credential that the held floor revokes at the same epoch, or without a suite that it retires, at a higher epoch too. The port adds another lineage's floor. One that raises the epoch and no longer lists the earlier revocations is installed."
	| held retiring |
	held := self floor: self floor01.
	self should: [ (self floorOf: 1 sequence: 13 epoch: 2 revoked: held revoked retired: #()) replacing: held ] raise: TesseraTrustRefused.
	self should: [ (self floorOf: 1 sequence: 13 epoch: 3 revoked: #() retired: #()) replacing: held ] raise: TesseraTrustRefused.
	self should: [ (self floorOf: 1 sequence: 13 epoch: 3 revoked: { (self credential: self node1) identity } retired: #()) replacing: held ] raise: TesseraTrustRefused.
	self should: [ (self floorOf: 2 sequence: 13 epoch: 3 revoked: held revoked retired: #()) replacing: held ] raise: TesseraTrustRefused.
	self assert: ((self floorOf: 1 sequence: 13 epoch: 4 revoked: #() retired: #()) replacing: held) sequence equals: 13.
	self assert: ((self floorOf: 1 sequence: 13 epoch: 3 revoked: (held revoked copyWith: (self credential: self node1) identity) retired: #()) replacing: held) revoked size equals: 2.
	retiring := self floorOf: 1 sequence: 13 epoch: 3 revoked: held revoked retired: #(2).
	self should: [ (self floorOf: 1 sequence: 14 epoch: 4 revoked: #() retired: #()) replacing: retiring ] raise: TesseraTrustRefused.
	self assert: ((self floorOf: 1 sequence: 14 epoch: 4 revoked: #() retired: #(1 2)) replacing: retiring) sequence equals: 14
]

{ #category : #tests }
TesseraTrustTest >> testAFloorSeesWhatARecordWasVerifiedUnder [
	"A verification record names the credential's suite beside its identity and epoch, so that a floor which retires the suite drops what was verified under it (TesseraFloor refusesRecord:; TM7's slice 7b)."
	| record |
	record := (TesseraStatement fromSigned: (self sign: (self stagedStatementFor: 3))) verifiedWith: self suite signer: (self credential: self node1) floor: (self floor: self floor01) roleKind: 1.
	self deny: ((self floor: self floor01) refusesRecord: record).
	self assert: ((self floorOf: 1 sequence: 13 epoch: 5 revoked: #() retired: #()) refusesRecord: record).
	self assert: ((self floorOf: 1 sequence: 13 epoch: 3 revoked: { record credential } retired: #()) refusesRecord: record).
	self assert: ((self floorOf: 1 sequence: 13 epoch: 3 revoked: #() retired: #(1)) refusesRecord: record).
	self deny: ((self floorOf: 1 sequence: 13 epoch: 3 revoked: #() retired: #(2)) refusesRecord: record)
]

{ #category : #tests }
TesseraTrustTest >> testAFloorAndACredentialAreWellFormed [
	"R9.3: revocations are identities of 48 bytes in their order, none twice, suites likewise; a credential's roles are roles, each with its scope, in their order."
	| first second |
	first := (self credential: self node2) identity.
	second := (self credential: self node1) identity.
	self assert: (self floorOf: 1 sequence: 12 epoch: 3 revoked: { second. first. second } retired: #(3 2 3)) revoked = { first. second }.
	{ { { second. first }. #() }. { { first. first }. #() }. { { #[1 2 3] }. #() }. { #(). #(3 2) }. { #(). #(2 2) } } do: [ :each |
		self should: [ self floor: { 43. 1. self deployment. 1. 12. 3. each first. each last } ] raise: TesseraTrustRefused ].
	{ { { 2. 7 } }. { { 1. nil } }. { { 9. nil } }. { { 8. nil } }. { { 3. nil }. { 2. nil } }. { { 2. nil }. { 2. nil } }. { 2 } } do: [ :each |
		self should: [ self credential: { 42. 1. self deployment. 1. 4. 'node-1' utf8Encoded. each. self machineKey } ] raise: TesseraTrustRefused ].
	self assert: (self credential: (self credentialRecordOf: 'node-1' roles: { { 7. 'caller-A' utf8Encoded }. { 2. nil } } epoch: 4)) roles size equals: 2
]

{ #category : #tests }
TesseraTrustTest >> testAFloorHoldsNoMoreRevocationsThanTheProfileAllows [
	"§6.5.3, 'The size of a floor statement': at the bound of 1,024 a floor is built and read; one more is neither."
	| identities floor |
	identities := (1 to: TesseraProfile revocationsBound + 1) collect: [ :i | | buffer |
		buffer := ByteBuffer new: 48.
		buffer at: 47 put: i // 256; at: 48 put: i \\ 256.
		buffer asByteArray ].
	floor := self floor: { 43. 1. self deployment. 1. 12. 3. (identities copyFrom: 1 to: 1024) asArray. #() }.
	self assert: floor revoked size equals: 1024.
	self should: [ self floor: { 43. 1. self deployment. 1. 12. 3. identities asArray. #() } ] raise: TesseraTrustRefused.
	self should: [ TesseraTrustRecords floorSuite: 1 deployment: self deployment lineage: 1 sequence: 12 epoch: 3 revoked: identities retiredSuites: #() ] raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraTrustTest >> testNoFalsifiedRecordIsTakenIll [
	"Each signed record is read or refused with TesseraTrustRefused, whatever stands where, before its signature is looked at and after."
	| signer floor |
	signer := self credential: self authority.
	floor := self floor: self floor01.
	self
		assert: (TesseraFalsifier refutationsOf: { { 'statement'. self sign: self certification } } refusing: { TesseraTrustRefused } do: [ :bytes |
			(TesseraStatement fromSigned: bytes) verifiedWith: self suite signer: signer floor: floor roleKind: 2 ])
		equals: ''.
	self
		assert: (TesseraFalsifier refutationsOf: { { 'credential'. self sign: self authority } } refusing: { TesseraTrustRefused } do: [ :bytes |
			| it |
			it := TesseraCredential fromSigned: bytes.
			floor refuses: it.
			it hasRoleKind: 2 scope: nil ])
		equals: ''.
	self
		assert: (TesseraFalsifier refutationsOf: { { 'floor'. self sign: self floor01 } } refusing: { TesseraTrustRefused } do: [ :bytes | (TesseraFloor fromSigned: bytes) refuses: signer ])
		equals: ''
]
