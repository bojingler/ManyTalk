"The sizes that signed objects reach (TESSERA §7.10, 'Sizes'; Appendix A, 'Channels and pending connections', 'Credentials', 'Signature sizes', 'Evidence awaiting verification'; TM7's slice 7i), with the true signatures and keys of TS-1 and over true loopback connections: the authority's loop, whose floor lists as many revocations as the profile allows, and a machine whose identity and roles are as long as the port provisions.

The cases: such a machine enrolls, opens its channel and renews, each message within its bound; an opening of exactly the opening bound is read and accepted, and a length one byte over it ends the connection with nothing more read; a machine or a floor one step over its bound is refused by the issuer; and the largest statement of each type that the port signs fits a control record, and the staging statement the evidence bound.

One case takes the names of a deployment and of both machines to their bounds, which a file or a runtime's secret could not have: it runs under TesseraSizedSuite, whose signatures and keys are as long as true ones.

An image without directories of keys and secrets, as the MCP server's, skips the cases of true keys."
Class {
	#name : #TesseraTrustSizesTest,
	#superclass : #TesseraIssuerTestCase,
	#instVars : [ 'suite', 'signedIssuer', 'fullFloor', 'deploymentName' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraTrustSizesTest >> bodySizeFor: aTrust [
	"The bytes of the opening message by which the machine of aTrust opens to the authority, its length's four not counted (R9.4)."
	^ (TesseraOpening
		initiate: aTrust
		role: self voter
		to: TesseraTestDeployment authorityMachine
		role: TesseraTrustRecords identityAuthority
		exporter: [ :context | TesseraSha384 digestOf: context ]) message size - 4
]

{ #category : #fixtures }
TesseraTrustSizesTest >> deployment [
	^ deploymentName ifNil: [ 'shop' utf8Encoded ]
]

{ #category : #fixtures }
TesseraTrustSizesTest >> identities: aCount [
	"So many identities of credentials, ascending."
	^ ((1 to: aCount) collect: [ :i | TesseraSha384 digestOf: (TesseraTce encode: i) ]) asArray
]

{ #category : #fixtures }
TesseraTrustSizesTest >> issuerSignedBy: aRootName [
	"Signed once for a case: a root signature takes a quarter of a second."
	signedIssuer isNil ifTrue: [ signedIssuer := super issuerSignedBy: aRootName ].
	^ signedIssuer
]

{ #category : #fixtures }
TesseraTrustSizesTest >> rolesOf: aMachine filling: aCount [
	"The role of a voter and a caller's, whose name fills the encoding of both with aMachine to aCount bytes."
	| of least roles |
	of := [ :length | { self voter. TesseraTrustRecords caller: (ByteArray new: length) } ].
	least := (TesseraTce encode: { aMachine utf8Encoded. of value: 1000 }) size.
	roles := of value: 1000 + aCount - least.
	self assert: (TesseraTce encode: { aMachine utf8Encoded. roles }) size equals: aCount.
	^ roles
]

{ #category : #fixtures }
TesseraTrustSizesTest >> suite [
	^ suite isNil ifTrue: [ super suite ] ifFalse: [ suite ]
]

{ #category : #fixtures }
TesseraTrustSizesTest >> trustFilling: aCount [
	"The trust of node-2, whose credential names a caller of aCount bytes beside the voter's role: no issuer of the port signs it, and it is well formed."
	^ self trustOf: 'node-2' roles: { self voter. TesseraTrustRecords caller: (ByteArray new: aCount) } floor: fullFloor
]

{ #category : #helpers }
TesseraTrustSizesTest >> withDeployment: aBlock [
	"Evaluate aBlock with new pairs and secrets and the authority's loop, whose issuer began with a floor that lists as many revocations as the profile allows; destroy them again whatever happens."
	| names secrets |
	(SystemTrust hasKeys and: [ SystemTrust hasSecrets ]) ifFalse: [ ^ self skip: 'no directories of keys and secrets are granted (manytalk test grants scratch ones)' ].
	loop stop.
	suite := TesseraSignedSuite new.
	names := #('root' 'issuer' 'authority' 'node-1' 'node-2').
	secrets := { TesseraTrustSuite masterSecretName. 'node-1.p1' }.
	names do: [ :each | suite destroyKey: each ].
	secrets do: [ :each | suite destroySecret: each ].
	^ [ | store |
		suite makeRootKey: 'root'; makeKey: 'issuer'; makeSecret: TesseraTrustSuite masterSecretName.
		fullFloor := self floor: 1 epoch: 1 revoked: (self identities: TesseraProfile revocationsBound).
		store := TesseraTrustStore on: TesseraTrustJournal inMemory suite: suite.
		self provision: store as: 'authority' number: 1.
		authority := TesseraIssuingAuthority store: store machines: TesseraTestDeployment voters lease: 4000000 journal: TesseraAuthorityJournal inMemory.
		authority record: { 91. authority clock. self issuerSignedBy: 'root'. fullFloor }.
		authority beginWith: (self issuerSignedBy: 'root').
		authority ensureGenesisHomes: 1.
		self serve: [ :each | each enrollingWith: TesseraTrustSuite masterSecretName announcing: [ :line | lines add: line ] ].
		aBlock value ] ensure: [
			names do: [ :each | suite destroyKey: each ].
			secrets do: [ :each | suite destroySecret: each ] ]
]

{ #category : #tests }
TesseraTrustSizesTest >> testTheLargestMessagesFitTheirBounds [
	"Appendix A: 'An opening message is at most 128 KiB ... The largest that this profile produces is about 80 KiB, most of it the floor statement and the issuer's credential'; 'The largest answer is about 86 KiB, which is an opening with an issued credential'. The port's identity and roles may add 4 KiB to a credential."
	self withDeployment: [
		| var link var payload roles store opening answer |
		self assert: fullFloor size <= TesseraProfile controlRecordBound.
		#('root' 'issuer' 'authority') do: [ :each | self assert: (suite publicKeyOf: each) size equals: (TesseraSizedSuite new publicKeyOf: each) size ].
		self assert: signedIssuer size equals: (TesseraSizedSuite new signRecord: (TesseraTrustRecords issuerSuite: 1 deployment: self deployment lineage: 1 publicKey: (suite publicKeyOf: 'issuer')) key: 'root') size.
		self assert: fullFloor size equals: (TesseraSizedSuite new signRecord: (TesseraFloor fromSigned: fullFloor) record key: 'issuer') size.
		roles := self rolesOf: 'node-1' filling: TesseraProfile machineBound.
		self should: [ self expect: 'node-1' roles: (self rolesOf: 'node-1' filling: TesseraProfile machineBound + 1) ] raise: TesseraAuthorityRefused.
		self assert: (self expect: 'node-1' roles: roles) equals: 1.
		store := self storeOf: 'node-1' number: 1.
		suite deriveSecret: store secretName from: TesseraTrustSuite masterSecretName info: (TesseraTce encode: (TesseraTrustRecords enrollmentSecretSuite: 1 deployment: self deployment lineage: 1 machine: 'node-1' utf8Encoded provisioning: 1)).
		link := self ask: store.
		self assert: link isDone description: link failure printString.
		self assert: store trust floor revoked size equals: TesseraProfile revocationsBound.
		opening := self bodySizeFor: store trust.
		answer := (self bodySizeOfAuthority) + store trust credential signed size.
		self assert: (opening between: 82000 and: 90000) description: opening printString.
		self assert: (answer between: 88000 and: 96000) description: answer printString.
		link := self channelOf: store.
		link write: TesseraAuthorityWire renewalRequest.
		self stepUntil: [ (payload := link nextPayload) notNil ].
		self assert: (payload size between: 85000 and: 100000) description: payload size printString.
		self assert: payload size < TesseraFrames maximumPayload.
		store trust takeRenewal: (TesseraAuthorityWire answerFrom: payload) last.
		self assert: lines isEmpty ]
]

{ #category : #helpers }
TesseraTrustSizesTest >> bodySizeOfAuthority [
	"The bytes of the authority's own opening to node-1."
	^ (TesseraOpening
		initiate: authority trust
		role: TesseraTrustRecords identityAuthority
		to: 'node-1' utf8Encoded
		role: self voter
		exporter: [ :context | TesseraSha384 digestOf: context ]) message size - 4
]

{ #category : #tests }
TesseraTrustSizesTest >> testAnOpeningAtTheBoundIsAcceptedAndOneByteMoreIsNot [
	"§6.5.4; §7.10, 'An opening that is too long'; R9.4: the length counts the array and not its own four bytes."
	self withDeployment: [
		| filled made link stranger |
		suite makeKey: 'node-2'.
		filled := 40000 + TesseraProfile openingBound - (self bodySizeFor: (self trustFilling: 40000)).
		made := self trustFilling: filled.
		self assert: (self bodySizeFor: made) equals: TesseraProfile openingBound.
		self assert: (self refusalOf: [ self bodySizeFor: (self trustFilling: filled + 1) ]) equals: 'an opening message over the opening bound'.
		link := self linkOf: made.
		self stepUntil: [ link isOpen or: [ link isClosed ] ].
		self assert: link isOpen description: link failure printString.
		stranger := NetSocket connectToPort: port timeoutMillis: 2000.
		stranger secureAs: #initiator.
		self stepUntil: [ stranger isSecured ].
		stranger write: (ByteArray withAll: #(0 2 0 1)).
		self stepUntil: [ (loop status last collect: [ :each | each last ]) includes: 'TesseraTrustRefused: an opening message over the opening bound' ].
		self assert: loop connections openingCount equals: 0.
		self assert: link isOpen.
		stranger close ]
]

{ #category : #helpers }
TesseraTrustSizesTest >> linkOf: aTrust [
	"A link by which the machine of aTrust, a voter, opens a channel to the authority."
	| made |
	made := TesseraConnections trust: aTrust.
	all add: made.
	^ made connectTo: TesseraTestDeployment authorityMachine port: port role: self voter peerRole: TesseraTrustRecords identityAuthority millis: 2000
]

{ #category : #tests }
TesseraTrustSizesTest >> testTheLargestStatementsFitTheirBounds [
	"A statement's integers at their largest; a caller's identity of 1,000 bytes, since a request key of at most 1 KiB holds it. 256 separately signed records take 'about 845 KiB of the 1 MiB entry bound' in signatures alone; with the statements that they sign they still fit, but for issuances to callers of such names, and no control entry of the port holds a signature."
	self withDeployment: [
		| most sized largest |
		most := 18446744073709551615.
		sized := [ :type :subject :fence :body | (suite
			signRecord: (TesseraTrustRecords statementSuite: 1 deployment: self deployment lineage: 1 type: type signer: authority credential identity subject: subject fence: fence body: body)
			key: authority keyName) size ].
		largest := {
			sized value: 2 value: { most. nil. nil } value: { 2. most } value: { most }.
			sized value: 3 value: { most. nil. nil } value: { 2. most } value: { most. most }.
			sized value: 13 value: { nil. nil. most } value: { 7. most } value: { 'node-1' utf8Encoded. ByteArray new: 16. most }.
			sized value: 14 value: { most. most. most } value: { 5. most } value: { most. ByteArray new: 48 } }.
		largest do: [ :each |
			self assert: (each between: 3373 and: 4096) description: each printString.
			self assert: each * TesseraProfile controlEntryRecords <= TesseraProfile entryBound ].
		self assert: (sized value: 1 value: { most. nil. nil } value: { 2. most } value: { most. ByteArray new: 1000 }) <= TesseraProfile controlRecordBound.
		self assert: 3373 * TesseraProfile controlEntryRecords equals: 863488.
		self assert: (self refusalOf: [ self floor: 2 epoch: 1 revoked: (self identities: TesseraProfile revocationsBound + 1) ]) equals: 'a floor with more revocations than the profile allows' ]
]

{ #category : #fixtures }
TesseraTrustSizesTest >> nameFor: someRoles beginning: aByte [
	"The identity of a machine that fills machineBound bytes with someRoles, as the canonical encodings count them."
	| of least |
	of := [ :length | (Array new: length withAll: aByte) asByteArray ].
	least := (TesseraTce encode: { of value: 1000. someRoles }) size.
	^ of value: 1000 + TesseraProfile machineBound - least
]

{ #category : #tests }
TesseraTrustSizesTest >> testTheLargestMessagesWithEveryNameAtItsBound [
	"Appendix A, 'Channels and pending connections' and 'Credentials': 'about 93 KiB with the names of the credential and the deployment at their bounds', and 'about 102 KiB' for the largest answer, both under the opening bound of 128 KiB. A deployment of 256 bytes, and the authority and a voter whose identities fill 4 KiB with their roles: the voter enrolls in band, opens its channel to the authority and renews, over the loop. A byte more is refused for each."
	| store link var payload its names var sizes channel |
	suite := TesseraSizedSuite new.
	loop stop.
	deploymentName := (Array new: TesseraProfile deploymentBound withAll: 100) asByteArray.
	fullFloor := self floor: 1 epoch: 1 revoked: (self identities: TesseraProfile revocationsBound).
	names := { self nameFor: { TesseraTrustRecords identityAuthority } beginning: 97. self nameFor: { self voter } beginning: 118 }.
	its := [ :machine | | made |
		made := TesseraTrustStore on: TesseraTrustJournal inMemory suite: suite.
		made provisionRootKey: (suite publicKeyOf: 'root') deployment: deploymentName lineage: 1 machine: machine issuerMachine: names first number: 1.
		made ].
	self should: [ (TesseraTrustStore on: TesseraTrustJournal inMemory suite: suite) provisionRootKey: (suite publicKeyOf: 'root') deployment: deploymentName , #[100] lineage: 1 machine: names first issuerMachine: names first number: 1 ] raise: TesseraTrustRefused.
	authority := TesseraIssuingAuthority store: (its value: names first) machines: TesseraTestDeployment voters lease: 4000000 journal: TesseraAuthorityJournal inMemory.
	authority record: { 91. authority clock. self issuerSignedBy: 'root'. fullFloor }.
	authority beginWith: (self issuerSignedBy: 'root').
	authority ensureGenesisHomes: 1.
	self serve: [ :each | each enrollingWith: TesseraTrustSuite masterSecretName announcing: [ :line | lines add: line ] ].
	self should: [ authority issuer provision: (names at: 2) , #[118] roles: { self voter } ] raise: TesseraAuthorityRefused.
	authority issuer provision: (names at: 2) roles: { self voter }.
	store := its value: (names at: 2).
	link := self ask: store.
	self assert: link isDone description: link failure printString.
	channel := (self connectionsOf: store) connectTo: names first port: port role: self voter peerRole: TesseraTrustRecords identityAuthority millis: 2000.
	self stepUntil: [ channel isOpen or: [ channel isClosed ] ].
	self assert: channel isOpen description: channel failure printString.
	sizes := { store trust. authority trust } collect: [ :each | (TesseraOpening
		initiate: each
		role: each credential roles first
		to: (each machineId = names first ifTrue: [ names at: 2 ] ifFalse: [ names first ])
		role: (each machineId = names first ifTrue: [ self voter ] ifFalse: [ TesseraTrustRecords identityAuthority ])
		exporter: [ :context | TesseraSha384 digestOf: context ]) message size - 4 ].
	sizes := sizes , { (self answerTo: store) size - 4 }.
	Transcript show: 'the largest messages with every name at its bound: an opening of ' , sizes first printString , ' bytes, the authority''s ' , (sizes at: 2) printString , ', the answer to an enrollment ' , (sizes at: 3) printString; cr.
	self assert: (sizes first between: 90 * 1024 and: 96 * 1024) description: sizes printString.
	self assert: ((sizes at: 3) between: 99 * 1024 and: 105 * 1024) description: sizes printString.
	self assert: (sizes allSatisfy: [ :each | each < TesseraProfile openingBound ]).
	channel write: TesseraAuthorityWire renewalRequest.
	self stepUntil: [ (payload := channel nextPayload) notNil ].
	self assert: payload size < TesseraFrames maximumPayload.
	store trust takeRenewal: (TesseraAuthorityWire answerFrom: payload) last.
	self assert: lines isEmpty
]

{ #category : #helpers }
TesseraTrustSizesTest >> answerTo: aStore [
	"What the authority's desk answers aStore's machine, which enrolls again over its key, with the length before it."
	| exporter asking request |
	exporter := [ :context | TesseraSha384 digestOf: context ].
	asking := aStore enrollmentOver: exporter.
	request := asking message.
	^ (TesseraIssuerDesk trust: authority trust records: authority issuer master: TesseraTrustSuite masterSecretName)
		answer: (request copyFrom: 5 to: request size)
		exporter: exporter
]
