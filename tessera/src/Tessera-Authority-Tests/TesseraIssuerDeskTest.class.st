"A machine's request to certify a key and the issuer's answer, both sides over connections whose exporters are numbered (TesseraKeyAsking, TesseraIssuerDesk; §6.5.3, 'Enrollment' and 'Key rotation'; R9.5, R9.6; §7.10's cases of provisioning and rotation as far as one exchange shows them). home is the trust of the issuer's own machine, 'authority', certified at its records."
Class {
	#name : #TesseraIssuerDeskTest,
	#superclass : #TesseraTrustTestCase,
	#instVars : [ 'journal', 'reading', 'records', 'desk', 'home' ],
	#category : 'Tessera-Authority-Tests'
}

{ #category : #helpers }
TesseraIssuerDeskTest >> answerTo: aMessage on: aConnection [
	^ self bodyOf: (desk answer: (self bodyOf: aMessage) exporter: (self exporter: aConnection))
]

{ #category : #helpers }
TesseraIssuerDeskTest >> asking: aTrust number: aNumber secret: aSecretName on: aConnection [
	^ TesseraKeyAsking for: aTrust provisioning: aNumber secret: aSecretName at: 'authority' utf8Encoded exporter: (self exporter: aConnection)
]

{ #category : #helpers }
TesseraIssuerDeskTest >> asking: aTrust on: aConnection [
	^ self asking: aTrust number: 1 secret: (self secretOf: aTrust machineId utf8Decoded number: 1) on: aConnection
]

{ #category : #helpers }
TesseraIssuerDeskTest >> bodyOf: aMessage [
	"aMessage without the four bytes that state its length."
	self assert: (TesseraTrustRecords openingLengthOf: (aMessage copyFrom: 1 to: 4)) equals: aMessage size - 4.
	^ aMessage copyFrom: 5 to: aMessage size
]

{ #category : #helpers }
TesseraIssuerDeskTest >> enrolled: aName [
	"The trust of a machine provisioned as a voter and enrolled over the key of its name."
	| trust asking |
	records provision: aName utf8Encoded roles: { self voter }.
	trust := self provisioned: aName.
	asking := self asking: trust on: 1.
	self assert: (asking receive: (self answerTo: (asking enroll: aName) on: 1)) equals: aName.
	^ trust
]

{ #category : #helpers }
TesseraIssuerDeskTest >> exporter: aConnection [
	^ [ :context | TesseraSha384 digestOf: (TesseraTce encode: { aConnection. context }) ]
]

{ #category : #helpers }
TesseraIssuerDeskTest >> provisioned: aName [
	^ TesseraMachineTrust suite: self suite rootKey: (TesseraDigestSuite publicKeyOf: 'root') deployment: self deployment lineage: 1 machine: aName utf8Encoded
]

{ #category : #helpers }
TesseraIssuerDeskTest >> recertify [
	"The issuer's own machine takes a credential at the present epoch from its records."
	home meetFloor: records floor signed issuer: (home issuerFrom: records signedIssuer).
	home installIssuer: records signedIssuer credential: (records certifyHere: 'authority' utf8Encoded over: (TesseraDigestSuite publicKeyOf: 'authority')) key: 'authority'
]

{ #category : #helpers }
TesseraIssuerDeskTest >> secretOf: aName number: aNumber [
	^ TesseraDigestSuite secretFrom: 'master' info: (TesseraTce encode: (TesseraTrustRecords enrollmentSecretSuite: 1 deployment: self deployment lineage: 1 machine: aName utf8Encoded provisioning: aNumber))
]

{ #category : #running }
TesseraIssuerDeskTest >> setUp [
	journal := OrderedCollection new.
	reading := 0.
	records := TesseraIssuerRecords suite: self suite deployment: self deployment lineage: 1 key: 'issuer' clock: [ reading ] recorder: [ :record | journal add: record ].
	records period: 100 bound: 4.
	records beginWith: (self issuerSignedBy: 'root').
	records provision: 'authority' utf8Encoded roles: { TesseraTrustRecords identityAuthority }.
	home := self provisioned: 'authority'.
	self recertify.
	desk := TesseraIssuerDesk trust: home records: records master: 'master'
]

{ #category : #'tests - enrollment' }
TesseraIssuerDeskTest >> testAFalseIssuerInstallsNothing [
	"§7.10, 'A false issuer'. A true floor beside a false proof may be installed, and is."
	| trust asking answer other refused |
	records provision: 'node-1' utf8Encoded roles: { self voter }.
	trust := self provisioned: 'node-1'.
	asking := self asking: trust on: 1.
	answer := self answerTo: (asking enroll: 'node-1') on: 1.
	other := [ :signed | TesseraTrustRecords partsOfSigned: signed ].
	refused := [ :index :value | self refusalOf: [ asking receive: (self with: index as: value in: answer) ] ].
	self assert: (refused value: 5 value: (other value: (self suite signRecord: (TesseraTrustRecords floorSuite: 1 deployment: self deployment lineage: 1 sequence: 1 epoch: 1 revoked: #() retiredSuites: #()) key: 'thief'))) equals: 'a signature that does not verify'.
	self assert: trust floor isNil.
	self assert: (refused value: 4 value: (other value: (self suite signRecord: (TesseraTrustRecords channelProofSide: 1 binding: (ByteArray new: 48) own: home credential identity peer: nil) key: 'authority'))) notNil.
	self assert: trust floor equals: records floor.
	self assert: (refused value: 5 value: (other value: (self suite signRecord: (TesseraTrustRecords floorSuite: 1 deployment: self deployment lineage: 1 sequence: 1 epoch: 1 revoked: #() retiredSuites: #()) key: 'thief'))) equals: 'a signature that does not verify'.
	self assert: (refused value: 1 value: (other value: (self credentialOf: 'authority' roles: { TesseraTrustRecords identityAuthority } epoch: 1 by: 'thief'))) equals: 'a signature that does not verify'.
	self assert: (refused value: 1 value: (other value: (self credentialOf: 'authority' roles: { self voter } epoch: 1 by: 'issuer'))) equals: 'a machine that is no identity authority'.
	self assert: (refused value: 6 value: (other value: (self credentialOf: 'node-2' roles: { self voter } epoch: 1 by: 'issuer'))) equals: 'a credential over a key that was not asked for'.
	self assert: (refused value: 6 value: (other value: (self credentialOf: 'node-1' roles: { self voter } epoch: 1 by: 'thief'))) equals: 'a signature that does not verify'.
	self assert: trust credential isNil.
	self assert: (asking receive: answer) equals: 'node-1'.
	self assert: (self refusalOf: [ asking receive: answer ]) equals: 'an answer to nothing'
]

{ #category : #'tests - enrollment' }
TesseraIssuerDeskTest >> testALostAnswerIsAskedForAgain [
	| trust first second count |
	records provision: 'node-1' utf8Encoded roles: { self voter }.
	trust := self provisioned: 'node-1'.
	first := self answerTo: ((self asking: trust on: 1) enroll: 'node-1') on: 1.
	count := journal size.
	self assert: trust credential isNil.
	second := self asking: trust on: 2.
	second receive: (self answerTo: (second enroll: 'node-1') on: 2).
	self assert: journal size equals: count.
	self assert: trust credential signed equals: (TesseraTce encode: ((TesseraTce decode: first) at: 6))
]

{ #category : #'tests - enrollment' }
TesseraIssuerDeskTest >> testAMachineEnrollsAndOpensChannels [
	"§7.10, 'First enrollment': it holds the issuer's floor and its credential, and opens a channel to another that enrolled."
	| one two opening answering |
	one := self enrolled: 'node-1'.
	two := self enrolled: 'node-2'.
	self assert: one floor equals: records floor.
	self assert: (one stands: one credential).
	self assert: one keyName equals: 'node-1'.
	opening := TesseraOpening initiate: one role: self voter to: 'node-2' utf8Encoded role: self voter exporter: (self exporter: 7).
	answering := TesseraOpening respond: two admitting: [ :context | true ] exporter: (self exporter: 7).
	answering receive: (self bodyOf: opening message).
	opening receive: (self bodyOf: answering message).
	self assert: opening channel peer machineId equals: 'node-2' utf8Encoded
]

{ #category : #'tests - enrollment' }
TesseraIssuerDeskTest >> testARequestBelongsToItsConnection [
	"§7.10, 'A request that is not of this connection': one recorded, or relayed by a machine in the middle, comes on a connection with another exporter; and an answer of another connection installs nothing."
	| trust asking message answer again |
	records provision: 'node-1' utf8Encoded roles: { self voter }.
	trust := self provisioned: 'node-1'.
	asking := self asking: trust on: 1.
	message := asking enroll: 'node-1'.
	self assert: (self refusalOf: [ self answerTo: message on: 2 ]) equals: 'a request that is not of this connection'.
	answer := self answerTo: message on: 1.
	again := self asking: trust on: 3.
	again enroll: 'node-1'.
	self assert: (self refusalOf: [ again receive: answer ]) notNil.
	self assert: trust credential isNil
]

{ #category : #'tests - key rotation' }
TesseraIssuerDeskTest >> testARotationAndItsLostAnswer [
	"§7.10, 'A rotation' and 'A lost answer': the second request over the same keys finds the rotation committed; the name answered says which key the record holds."
	| trust old order again count unordered |
	trust := self enrolled: 'node-1'.
	old := trust credential.
	order := records order: 'node-1' utf8Encoded caller: 'ops' utf8Encoded key: #[1].
	self answerTo: ((self asking: trust on: 2) rotateFrom: 'node-1' to: 'node-1b' order: order) on: 2.
	count := journal size.
	again := self asking: trust on: 3.
	self assert: (again receive: (self answerTo: (again rotateFrom: 'node-1' to: 'node-1b' order: order) on: 3)) equals: 'node-1b'.
	self assert: journal size equals: count.
	self assert: trust keyName equals: 'node-1b'.
	self deny: (trust stands: old).
	self assert: (trust stands: trust credential).
	unordered := self asking: trust on: 4.
	self assert: (unordered receive: (self answerTo: (unordered rotateFrom: 'node-1b' to: 'node-1c' order: order) on: 4)) equals: 'node-1b'.
	self assert: records contestedMachines isEmpty
]

{ #category : #'tests - enrollment' }
TesseraIssuerDeskTest >> testAnIssuerBelowItsOwnFloorAnswersNothing [
	"The issuer's own machine renews at its records before the floor passes its credential, or answers no one."
	| trust asking again |
	trust := self enrolled: 'node-1'.
	reading := 100.
	records turnEpochs.
	reading := 200.
	records turnEpochs.
	asking := self asking: trust on: 2.
	self assert: (self refusalOf: [ self answerTo: (asking enroll: 'node-1') on: 2 ]) equals: 'this machine''s own credential does not stand'.
	self recertify.
	again := self asking: trust on: 3.
	self assert: (again receive: (self answerTo: (again enroll: 'node-1') on: 3)) equals: 'node-1'.
	self assert: trust credential epoch equals: 3
]

{ #category : #'tests - key rotation' }
TesseraIssuerDeskTest >> testBothHalvesOfARotationAreNeeded [
	"§7.10, 'Both halves are needed'."
	| trust order uncoded message signatures stranger count |
	trust := self enrolled: 'node-1'.
	order := records order: 'node-1' utf8Encoded caller: 'ops' utf8Encoded key: #[1].
	count := journal size.
	uncoded := (self asking: trust number: 1 secret: 'another' on: 2) rotateFrom: 'node-1' to: 'node-1b' order: order.
	self assert: (self refusalOf: [ self answerTo: uncoded on: 2 ]) equals: 'a code that does not verify'.
	message := self bodyOf: ((self asking: trust on: 2) rotateFrom: 'node-1' to: 'node-1b' order: order).
	signatures := (TesseraTce decode: message) at: 3.
	{ #[0]. #(). { #[0]. signatures at: 2 }. { signatures first } } do: [ :each |
		self assert: (self refusalOf: [ desk answer: (self with: 3 as: each in: message) exporter: (self exporter: 2) ]) equals: 'a request not signed by both keys it names' ].
	self assert: journal size equals: count.
	stranger := (self asking: trust on: 2) rotateFrom: 'thief' to: 'thief-2' order: order.
	self assert: (self refusalOf: [ self answerTo: stranger on: 2 ]) equals: 'a request that the record refuses'.
	self assert: records contestedMachines asArray equals: { 'node-1' utf8Encoded }.
	self deny: (records floor refuses: trust credential)
]

{ #category : #'tests - enrollment' }
TesseraIssuerDeskTest >> testTheCodeIsJudgedBeforeAnySignature [
	"§7.10, 'A wrong secret': the code of another secret, number or machine, and an identity without a record; the signature is spoiled too, and is never what the refusal names."
	| trust count refused |
	records provision: 'node-1' utf8Encoded roles: { self voter }.
	trust := self provisioned: 'node-1'.
	count := journal size.
	refused := [ :asking | self refusalOf: [ desk answer: (self with: 3 as: #[0] in: (self bodyOf: (asking enroll: 'node-1'))) exporter: (self exporter: 1) ] ].
	self assert: (refused value: (self asking: trust number: 1 secret: 'another' on: 1)) equals: 'a code that does not verify'.
	self assert: (refused value: (self asking: trust number: 1 secret: (self secretOf: 'node-1' number: 2) on: 1)) equals: 'a code that does not verify'.
	self assert: (refused value: (self asking: trust number: 1 secret: (self secretOf: 'node-2' number: 1) on: 1)) equals: 'a code that does not verify'.
	self assert: (refused value: (self asking: trust number: 2 secret: (self secretOf: 'node-1' number: 2) on: 1)) equals: 'no enabled record of that machine and number'.
	self assert: (refused value: (self asking: (self provisioned: 'node-9') on: 1)) equals: 'no enabled record of that machine and number'.
	self assert: (refused value: (self asking: trust on: 1)) equals: 'a request not signed by the key it names'.
	self assert: journal size equals: count
]

{ #category : #'tests - enrollment' }
TesseraIssuerDeskTest >> testWhoAnswersAndWhat [
	"R9.5, 'Telling the openings apart' and check 1."
	| trust asking other body elsewhere |
	trust := self enrolled: 'node-1'.
	asking := self asking: trust on: 1.
	body := self bodyOf: (asking enroll: 'node-1').
	self assert: (TesseraIssuerDesk isRequest: body).
	self deny: (TesseraIssuerDesk isRequest: (TesseraTce encode: #(1 2 3 4 5))).
	self deny: (TesseraIssuerDesk isRequest: #[255]).
	self assert: (self refusalOf: [ desk answer: (TesseraTce encode: #(1 2 3)) exporter: (self exporter: 1) ]) equals: 'malformed: not a request to certify a key'.
	self assert: (self refusalOf: [ desk answer: (self with: 2 as: (TesseraTce encode: #(45 1)) in: body) exporter: (self exporter: 1) ]) equals: 'malformed: not a request to certify a key'.
	other := TesseraIssuerDesk trust: trust records: records master: 'master'.
	self assert: (self refusalOf: [ other answer: body exporter: (self exporter: 1) ]) equals: 'a context that names another responder'.
	elsewhere := TesseraKeyAsking for: trust provisioning: 1 secret: 'any' at: 'node-1' utf8Encoded exporter: (self exporter: 1).
	self assert: (self refusalOf: [ other answer: (self bodyOf: (elsewhere enroll: 'node-1')) exporter: (self exporter: 1) ]) equals: 'a role this machine does not hold'
]

{ #category : #helpers }
TesseraIssuerDeskTest >> with: anIndex as: aValue in: someBytes [
	"The array that someBytes encode, with aValue as its element anIndex."
	| parts |
	parts := OrderedCollection withAll: (TesseraTce decode: someBytes).
	parts at: anIndex put: aValue.
	^ TesseraTce encode: parts asArray
]

{ #category : #'tests - bytes from outside' }
TesseraIssuerDeskTest >> testNoFalsificationIsTakenIll [
	"Whatever a stranger sends in place of a request to certify a key, the desk refuses it with TesseraTrustRefused, or answers where nothing that counts was changed; and so does a machine with what comes in place of the answer."
	| trust asking request answer |
	records provision: 'node-1' utf8Encoded roles: { self voter }.
	trust := self provisioned: 'node-1'.
	asking := self asking: trust on: 1.
	request := self bodyOf: (asking enroll: 'node-1').
	self
		assert: (TesseraFalsifier refutationsOf: { { 'request'. request } } refusing: { TesseraTrustRefused } do: [ :bytes |
			TesseraIssuerDesk isRequest: bytes.
			desk answer: bytes exporter: (self exporter: 1) ])
		equals: ''.
	answer := self bodyOf: (desk answer: request exporter: (self exporter: 1)).
	self
		assert: (TesseraFalsifier refutationsOf: { { 'answer'. answer } } refusing: { TesseraTrustRefused } do: [ :bytes | | again |
			again := self asking: trust on: 1.
			again enroll: 'node-1'.
			again receive: bytes ])
		equals: ''
]
