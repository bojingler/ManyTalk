"What an issuer records and grants (TesseraIssuerRecords; §6.5.3, 'The enrollment record' to 'What key rotation keeps'; the cases of §7.10 on provisioning, enrollment, renewal and key rotation that a machine's channel plays no part in). The recorder keeps each record as its encoding decodes, and fails once it holds limit of them, as an authority that stops before a record is durable."
Class {
	#name : #TesseraIssuerRecordsTest,
	#superclass : #TesseraTrustTestCase,
	#instVars : [ 'journal', 'reading', 'limit' ],
	#category : 'Tessera-Authority-Tests'
}

{ #category : #helpers }
TesseraIssuerRecordsTest >> begun [
	| found |
	found := self blank.
	found beginWith: (self issuerSignedBy: 'root').
	^ found
]

{ #category : #helpers }
TesseraIssuerRecordsTest >> blank [
	"An issuer before its first record, on my journal, with a period of 100 microseconds and a floor of at most 4 revocations."
	| found |
	found := TesseraIssuerRecords
		suite: self suite
		deployment: self deployment
		lineage: 1
		key: 'issuer'
		clock: [ reading ]
		recorder: [ :record |
			(limit notNil and: [ journal size >= limit ]) ifTrue: [ TesseraAuthorityUnavailable new signal: 'stopped' ].
			journal add: (TesseraTce decode: (TesseraTce encode: record)) ].
	found period: 100 bound: 4.
	^ found
]

{ #category : #helpers }
TesseraIssuerRecordsTest >> factsOf: anIssuer [
	"What anIssuer holds of three machines, its floor and its epoch, for a comparison."
	^ { anIssuer epoch. anIssuer floor isNil ifTrue: [ nil ] ifFalse: [ anIssuer floor signed ]. #('node-1' 'node-2' 'node-3') collect: [ :each |
		| record |
		record := anIssuer enrollmentOf: (self machine: each).
		{ record isNil ifTrue: [ nil ] ifFalse: [ { record provisioning. record firstNumber. record isEnabled. record certifiedKey. record isContested } ].
		(anIssuer standingOf: (self machine: each)) collect: [ :entry | entry at: 4 ].
		anIssuer ordersOf: (self machine: each) } ] }
]

{ #category : #helpers }
TesseraIssuerRecordsTest >> key: aName [
	^ TesseraDigestSuite publicKeyOf: aName
]

{ #category : #helpers }
TesseraIssuerRecordsTest >> keyOf: signedCredential [
	^ (TesseraCredential fromSigned: signedCredential) publicKey
]

{ #category : #helpers }
TesseraIssuerRecordsTest >> machine: aName [
	^ aName utf8Encoded
]

{ #category : #helpers }
TesseraIssuerRecordsTest >> on: anIssuer enrolled: aName [
	"The identity of the first credential of the machine aName, provisioned and enrolled over a key of its name."
	anIssuer provision: (self machine: aName) roles: { self voter }.
	^ (TesseraCredential fromSigned: (anIssuer enroll: (self machine: aName) over: (self key: aName))) identity
]

{ #category : #helpers }
TesseraIssuerRecordsTest >> refusedBy: aBlock [
	"The words in which the authority refuses aBlock, or nil."
	^ [ aBlock value. nil ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ]
]

{ #category : #helpers }
TesseraIssuerRecordsTest >> replayed [
	"An issuer that starts on what my journal holds."
	| found |
	found := self blank.
	journal do: [ :each | found apply: each ].
	^ found
]

{ #category : #helpers }
TesseraIssuerRecordsTest >> rotationOf: aName from: anOldName to: aNewName order: anOrder [
	^ self rotationOf: aName number: 1 from: anOldName to: aNewName order: anOrder
]

{ #category : #helpers }
TesseraIssuerRecordsTest >> rotationOf: aName number: aNumber from: anOldName to: aNewName order: anOrder [
	^ TesseraRotation of: (TesseraTrustRecords rotationSuite: 1 deployment: self deployment lineage: 1 machine: (self machine: aName) provisioning: aNumber oldKey: (self key: anOldName) newKey: (self key: aNewName) order: anOrder binding: (ByteArray new: 48))
]

{ #category : #'tests - restart' }
TesseraIssuerRecordsTest >> script: anIssuer [
	"One act of each kind."
	| identity order other |
	self on: anIssuer enrolled: 'node-1'.
	identity := self on: anIssuer enrolled: 'node-2'.
	self on: anIssuer enrolled: 'node-3'.
	anIssuer enroll: (self machine: 'node-3') over: (self key: 'thief').
	reading := 100.
	anIssuer turnEpochs.
	anIssuer renew: (self machine: 'node-1') over: (self key: 'node-1').
	order := anIssuer order: (self machine: 'node-1') caller: 'ops' utf8Encoded key: #[1].
	anIssuer rotate: (self rotationOf: 'node-1' from: 'node-1' to: 'node-1b' order: order).
	anIssuer clearMarkOf: (self machine: 'node-3').
	anIssuer revoke: identity caller: 'ops' utf8Encoded key: #[2].
	anIssuer exclude: (self machine: 'node-3').
	anIssuer giveNewSecrets.
	other := anIssuer order: (self machine: 'node-1') caller: 'ops' utf8Encoded key: #[3].
	anIssuer withdraw: other caller: 'ops' utf8Encoded key: #[4].
	reading := 200.
	anIssuer turnEpochs.
	anIssuer provision: (self machine: 'node-3') roles: { self voter }
]

{ #category : #running }
TesseraIssuerRecordsTest >> setUp [
	journal := OrderedCollection new.
	reading := 0.
	limit := nil
]

{ #category : #'tests - enrollment' }
TesseraIssuerRecordsTest >> testAFirstEnrollmentCertifiesItsKey [
	"§7.10, 'First enrollment', 'A lost answer' and 'The secret is not enough beside a credential that stands'."
	| issuer node signed credential count |
	issuer := self begun.
	node := self machine: 'node-1'.
	self assert: (issuer provision: node roles: { self voter }) equals: 1.
	self assert: (issuer admits: node provisioning: 1).
	self deny: (issuer admits: node provisioning: 2).
	self deny: (issuer admits: (self machine: 'node-2') provisioning: 1).
	signed := issuer enroll: node over: (self key: 'node-1').
	credential := (TesseraCredential fromSigned: signed) verifiedBy: self suite issuerKey: (self key: 'issuer').
	self assert: credential epoch equals: 1.
	self assert: credential machineId equals: node.
	self assert: (credential hasRoleKind: 1 scope: 3).
	self deny: (issuer floor refuses: credential).
	count := journal size.
	self assert: (issuer enroll: node over: (self key: 'node-1')) equals: signed.
	self assert: journal size equals: count.
	self assert: (issuer enroll: node over: (self key: 'thief')) isNil.
	self assert: (issuer enroll: node over: (self key: 'thief')) isNil.
	self assert: journal size equals: count + 1.
	self assert: issuer contestedMachines asArray equals: { node }.
	self assert: (issuer enroll: node over: (self key: 'node-1')) equals: signed.
	issuer clearMarkOf: node.
	self assert: issuer contestedMachines isEmpty
]

{ #category : #'tests - enrollment' }
TesseraIssuerRecordsTest >> testAKeyIsCertifiedForOneMachine [
	| issuer other |
	issuer := self begun.
	other := self machine: 'node-2'.
	self on: issuer enrolled: 'node-1'.
	issuer provision: other roles: { self voter }.
	self assert: (issuer enroll: other over: (self key: 'node-1')) isNil.
	self assert: issuer contestedMachines asArray equals: { other }.
	self assert: (issuer certifyHere: other over: (self key: 'node-2')) notNil
]

{ #category : #'tests - enrollment' }
TesseraIssuerRecordsTest >> testALapseIsEnrolledOverTheCertifiedKeyAlone [
	"§7.10, 'A missed rotation' and 'A secret taken, and a lapse'."
	| issuer node second |
	issuer := self begun.
	node := self machine: 'node-1'.
	self on: issuer enrolled: 'node-1'.
	reading := 100.
	issuer turnEpochs.
	reading := 200.
	issuer turnEpochs.
	self assert: (issuer standingOf: node) isEmpty.
	self assert: (issuer renew: node over: (self key: 'node-1')) isNil.
	self assert: (issuer enroll: node over: (self key: 'thief')) isNil.
	self assert: issuer contestedMachines size equals: 1.
	second := TesseraCredential fromSigned: (issuer enroll: node over: (self key: 'node-1')).
	self assert: second epoch equals: 3.
	self assert: second publicKey equals: (self key: 'node-1')
]

{ #category : #'tests - enrollment' }
TesseraIssuerRecordsTest >> testAnUnusedOrderOutlivesAnExclusion [
	"§6.5.3, 'Key rotation' 1: an exclusion and a provisioning again leave an unused order in place. The machine, certified over another key by its first enrollment, rotates that one once more on it, and the order is used."
	| issuer node order |
	issuer := self begun.
	node := self machine: 'node-1'.
	issuer revoke: (self on: issuer enrolled: 'node-1') caller: 'ops' utf8Encoded key: #[1].
	self assert: (issuer provision: node roles: { self voter }) equals: 2.
	issuer enroll: node over: (self key: 'node-1b').
	order := issuer order: node caller: 'ops' utf8Encoded key: #[2].
	issuer revoke: (issuer standingOf: node) first first caller: 'ops' utf8Encoded key: #[3].
	self assert: (issuer ordersOf: node) equals: { order }.
	self assert: (issuer provision: node roles: { self voter }) equals: 3.
	self assert: (issuer ordersOf: node) equals: { order }.
	issuer enroll: node over: (self key: 'node-1c').
	self assert: (self keyOf: (issuer rotate: (self rotationOf: 'node-1' number: 3 from: 'node-1c' to: 'node-1d' order: order))) equals: (self key: 'node-1d').
	self assert: (issuer ordersOf: node) isEmpty.
	self assert: (issuer standingOf: node) size equals: 1.
	self assert: issuer contestedMachines isEmpty
]

{ #category : #'tests - enrollment' }
TesseraIssuerRecordsTest >> testAMachineProvisionedAgainHasAnotherKeyAndOneHolder [
	"§6.5.3, 'Exclusion', in good order; §7.10, 'A lost key pair' and 'A renewal keeps the key': the old credential stands until the floor passes it, the machine is provisioned again only then, and the old key is refused for ever."
	| issuer node |
	issuer := self begun.
	node := self machine: 'node-1'.
	self on: issuer enrolled: 'node-1'.
	self assert: (self refusedBy: [ issuer provision: node roles: { self voter } ]) equals: 'a machine is excluded before it is provisioned again'.
	issuer exclude: node.
	self assert: issuer floor revoked isEmpty.
	self assert: (issuer renew: node over: (self key: 'node-1')) isNil.
	self assert: (issuer enroll: node over: (self key: 'node-1')) isNil.
	self assert: (self refusedBy: [ issuer provision: node roles: { self voter } ]) equals: 'a machine is provisioned again once none of its credentials stands'.
	reading := 100.
	issuer turnEpochs.
	self assert: (self refusedBy: [ issuer provision: node roles: { self voter } ]) equals: 'a machine is provisioned again once none of its credentials stands'.
	reading := 200.
	issuer turnEpochs.
	self assert: (issuer provision: node roles: { self voter }) equals: 2.
	self assert: issuer contestedMachines isEmpty.
	self assert: (self keyOf: (issuer enroll: node over: (self key: 'node-1b'))) equals: (self key: 'node-1b').
	self assert: issuer contestedMachines isEmpty.
	self assert: (issuer enroll: node over: (self key: 'node-1')) isNil
]

{ #category : #'tests - epochs' }
TesseraIssuerRecordsTest >> testARenewalKeepsTheKeyAndTellsOfOrders [
	| issuer node order answer |
	issuer := self begun.
	node := self machine: 'node-1'.
	self on: issuer enrolled: 'node-1'.
	order := issuer order: node caller: 'ops' utf8Encoded key: 'k1' utf8Encoded.
	reading := 100.
	self assert: issuer turnEpochs.
	self assert: (issuer renew: node over: (self key: 'other')) isNil.
	answer := issuer renew: node over: (self key: 'node-1').
	self assert: (TesseraCredential fromSigned: answer first) epoch equals: 2.
	self assert: (answer at: 2) equals: { order }.
	self assert: (issuer standingOf: node) size equals: 2.
	self assert: (issuer renew: node over: (self key: 'node-1')) first equals: answer first.
	self assert: issuer contestedMachines isEmpty
]

{ #category : #'tests - revocation' }
TesseraIssuerRecordsTest >> testARevocationExcludesItsMachine [
	"§7.10, 'Exclusion' and 'Revocation is an act of §6.3'."
	| issuer node identity ops count |
	issuer := self begun.
	node := self machine: 'node-1'.
	ops := 'ops' utf8Encoded.
	identity := self on: issuer enrolled: 'node-1'.
	reading := 100.
	issuer turnEpochs.
	issuer renew: node over: (self key: 'node-1').
	self assert: (self refusedBy: [ issuer revoke: node caller: ops key: 'r1' utf8Encoded ]) equals: 'no credential of that identity stands'.
	issuer revoke: identity caller: ops key: 'r1' utf8Encoded.
	count := journal size.
	issuer revoke: identity caller: ops key: 'r1' utf8Encoded.
	self assert: journal size equals: count.
	self assert: (self refusedBy: [ issuer order: node caller: ops key: 'r1' utf8Encoded ]) equals: 'the key names another request'.
	self assert: issuer floor revoked equals: { identity }.
	self assert: { issuer floor sequence. issuer floor epoch } equals: #(2 1) asArray.
	self assert: (issuer standingOf: node) size equals: 1.
	self assert: (issuer renew: node over: (self key: 'node-1')) isNil.
	self assert: (issuer enroll: node over: (self key: 'node-1')) isNil.
	self deny: (issuer admits: node provisioning: 1)
]

{ #category : #'tests - key rotation' }
TesseraIssuerRecordsTest >> testARotationIsOneTransition [
	"§7.10, 'A rotation' and 'A lost answer'."
	| issuer node order rotation signed count floor after |
	issuer := self begun.
	node := self machine: 'node-1'.
	self on: issuer enrolled: 'node-1'.
	reading := 100.
	issuer turnEpochs.
	issuer renew: node over: (self key: 'node-1').
	order := issuer order: node caller: 'ops' utf8Encoded key: #[1].
	self assert: (issuer order: node caller: 'ops' utf8Encoded key: #[1]) equals: order.
	count := journal size.
	rotation := self rotationOf: 'node-1' from: 'node-1' to: 'node-1b' order: order.
	signed := issuer rotate: rotation.
	self assert: (journal at: count + 1) first equals: 95.
	self assert: (self keyOf: signed) equals: (self key: 'node-1b').
	floor := issuer floor.
	self assert: floor revoked size equals: 2.
	self deny: (floor refuses: (TesseraCredential fromSigned: signed)).
	self assert: (issuer enrollmentOf: node) certifiedKey equals: (self key: 'node-1b').
	self assert: (issuer enrollmentOf: node) isEnabled.
	self assert: (issuer ordersOf: node) isEmpty.
	"Two revocations are half of the list: the epoch advanced, and the answer is at the current one."
	self assert: { issuer epoch. issuer floor epoch } equals: #(3 1) asArray.
	self assert: (TesseraCredential fromSigned: signed) epoch equals: 3.
	after := journal size.
	self assert: (issuer rotate: rotation) equals: signed.
	self assert: journal size equals: after.
	reading := 200.
	issuer turnEpochs.
	self assert: (TesseraCredential fromSigned: (issuer rotate: rotation)) epoch equals: issuer epoch.
	self assert: journal last first equals: 94.
	self assert: (issuer standingOf: node) size equals: 2.
	self assert: issuer contestedMachines isEmpty
]

{ #category : #'tests - restart' }
TesseraIssuerRecordsTest >> testEachActIsWholeOrNotAtAll [
	"§7.10, 'A crash in the transition': stopped before each of its records is durable, the issuer that starts again holds what the stopped one held, the act whole or not at all."
	| whole |
	self script: self begun.
	whole := journal size.
	self assert: (journal collect: [ :each | each first ]) asSet size equals: 13.
	1 to: whole do: [ :n |
		| issuer again |
		self setUp.
		limit := n.
		issuer := self begun.
		[ self script: issuer ] on: TesseraAuthorityUnavailable do: [ :e | e return: nil ].
		self assert: journal size equals: n.
		again := self replayed.
		self assert: (self factsOf: again) equals: (self factsOf: issuer).
		(again standingOf: (self machine: 'node-1')) do: [ :each |
			self assert: (each at: 3) equals: (again enrollmentOf: (self machine: 'node-1')) certifiedKey ] ]
]

{ #category : #'tests - key rotation' }
TesseraIssuerRecordsTest >> testNoOrderNoRotation [
	"§7.10, 'No order, no rotation': each is answered over the old key, nothing revoked, no mark."
	| issuer node others withdrawn before |
	issuer := self begun.
	node := self machine: 'node-1'.
	self on: issuer enrolled: 'node-1'.
	self on: issuer enrolled: 'node-2'.
	others := issuer order: (self machine: 'node-2') caller: 'ops' utf8Encoded key: #[1].
	withdrawn := issuer order: node caller: 'ops' utf8Encoded key: #[2].
	issuer withdraw: withdrawn caller: 'ops' utf8Encoded key: #[3].
	issuer withdraw: withdrawn caller: 'ops' utf8Encoded key: #[3].
	self assert: (self refusedBy: [ issuer withdraw: withdrawn caller: 'ops' utf8Encoded key: #[4] ]) equals: 'no unused order of that identifier'.
	self assert: (self refusedBy: [ issuer order: (self machine: 'node-9') caller: 'ops' utf8Encoded key: #[5] ]) equals: 'no machine of that identity'.
	before := journal size.
	{ ByteArray new: 16. others. withdrawn } do: [ :each |
		self assert: (self keyOf: (issuer rotate: (self rotationOf: 'node-1' from: 'node-1' to: 'node-1b' order: each))) equals: (self key: 'node-1') ].
	self assert: (self keyOf: (issuer rotate: (self rotationOf: 'node-2' from: 'node-2' to: 'node-1' order: others))) equals: (self key: 'node-2').
	self assert: (self keyOf: (issuer rotate: (self rotationOf: 'node-2' from: 'node-2' to: 'node-2' order: others))) equals: (self key: 'node-2').
	self assert: journal size equals: before.
	self assert: (issuer ordersOf: (self machine: 'node-2')) equals: { others }
]

{ #category : #'tests - key rotation' }
TesseraIssuerRecordsTest >> testOfTwoRotationsOneCommits [
	"§7.10, 'Two requests at once', 'A replaced key at a lapse' and 'Both halves are needed'."
	| issuer node order again |
	issuer := self begun.
	node := self machine: 'node-1'.
	self on: issuer enrolled: 'node-1'.
	order := issuer order: node caller: 'ops' utf8Encoded key: #[1].
	self assert: (issuer rotate: (self rotationOf: 'node-1' from: 'node-1' to: 'node-1b' order: order)) notNil.
	self assert: (issuer rotate: (self rotationOf: 'node-1' from: 'node-1' to: 'node-1c' order: order)) isNil.
	self assert: issuer contestedMachines asArray equals: { node }.
	issuer clearMarkOf: node.
	self assert: (self keyOf: (issuer rotate: (self rotationOf: 'node-1' from: 'node-1b' to: 'node-1c' order: order))) equals: (self key: 'node-1b').
	self assert: issuer contestedMachines isEmpty.
	reading := 100.
	issuer turnEpochs.
	reading := 200.
	issuer turnEpochs.
	self assert: (issuer standingOf: node) isEmpty.
	again := issuer order: node caller: 'ops' utf8Encoded key: #[2].
	self assert: (issuer enroll: node over: (self key: 'node-1')) isNil.
	self assert: (issuer rotate: (self rotationOf: 'node-1' from: 'node-1' to: 'thief' order: again)) isNil.
	self assert: (issuer rotate: (self rotationOf: 'node-1' from: 'thief' to: 'thief-2' order: again)) isNil.
	self assert: issuer contestedMachines asArray equals: { node }.
	self assert: (self keyOf: (issuer enroll: node over: (self key: 'node-1b'))) equals: (self key: 'node-1b')
]

{ #category : #'tests - epochs' }
TesseraIssuerRecordsTest >> testTheFloorFollowsOnePeriodBehind [
	| issuer |
	issuer := self begun.
	self assert: issuer nextTurnAt equals: 100.
	reading := 99.
	self deny: issuer turnEpochs.
	reading := 100.
	self assert: issuer turnEpochs.
	self assert: { issuer epoch. issuer floor epoch. issuer floor sequence. issuer nextTurnAt } equals: #(2 1 1 200) asArray.
	self deny: issuer turnEpochs.
	reading := 250.
	self assert: issuer turnEpochs.
	self assert: { issuer epoch. issuer floor epoch. issuer floor sequence. issuer nextTurnAt } equals: #(3 2 2 350) asArray
]

{ #category : #'tests - revocation' }
TesseraIssuerRecordsTest >> testTheListAtHalfAndAtItsBound [
	"§7.10, 'Ordinary revocation' and 'A forced rise', with a bound of 4: at the half the epoch advances once and the floor stays; the fifth revocation forces the floor up to that epoch, and who renewed is not refused."
	| issuer ids ops |
	issuer := self begun.
	ops := 'ops' utf8Encoded.
	ids := (1 to: 5) collect: [ :n | self on: issuer enrolled: 'old-' , n printString ].
	self on: issuer enrolled: 'node-1'.
	self on: issuer enrolled: 'node-2'.
	issuer revoke: ids first caller: ops key: #[1].
	self assert: issuer epoch equals: 1.
	issuer revoke: (ids at: 2) caller: ops key: #[2].
	self assert: { issuer epoch. issuer floor epoch } equals: #(2 1) asArray.
	issuer renew: (self machine: 'node-1') over: (self key: 'node-1').
	issuer revoke: (ids at: 3) caller: ops key: #[3].
	self deny: (issuer forcesRise: 1).
	issuer revoke: (ids at: 4) caller: ops key: #[4].
	self assert: { issuer epoch. issuer floor epoch. issuer floor revoked size } equals: #(2 1 4) asArray.
	self assert: (issuer forcesRise: 1).
	issuer revoke: (ids at: 5) caller: ops key: #[5].
	self assert: { issuer epoch. issuer floor epoch. issuer floor revoked size. issuer floor sequence } equals: #(2 2 0 6) asArray.
	self assert: (issuer standingOf: (self machine: 'node-1')) size equals: 1.
	self assert: (issuer standingOf: (self machine: 'node-2')) isEmpty.
	self assert: (issuer enroll: (self machine: 'old-1') over: (self key: 'old-1')) isNil.
	self assert: (issuer enroll: (self machine: 'node-2') over: (self key: 'node-2')) notNil
]

{ #category : #'tests - revocation' }
TesseraIssuerRecordsTest >> testAMachineIsProvisionedAgainAtOnceWhenAllIsRevoked [
	"An operator who will not wait for the floor revokes every credential that stands; one left standing holds the provisioning back."
	| issuer node first last |
	issuer := self begun.
	node := self machine: 'node-1'.
	first := self on: issuer enrolled: 'node-1'.
	reading := 100.
	issuer turnEpochs.
	last := (TesseraCredential fromSigned: (issuer renew: node over: (self key: 'node-1')) first) identity.
	issuer revoke: first caller: 'ops' utf8Encoded key: #[1].
	self assert: (self refusedBy: [ issuer provision: node roles: { self voter } ]) equals: 'a machine is provisioned again once none of its credentials stands'.
	issuer revoke: last caller: 'ops' utf8Encoded key: #[2].
	self assert: (issuer provision: node roles: { self voter }) equals: 2.
	self assert: (self keyOf: (issuer enroll: node over: (self key: 'node-1b'))) equals: (self key: 'node-1b').
	self assert: issuer contestedMachines isEmpty
]

{ #category : #tests }
TesseraIssuerRecordsTest >> testAtMostThreeEpochsStand [
	"§6.5.3, 'Epoch and floor' and 'Advancing early'; Appendix A, 'Credentials' (a credential serves two periods at most): time, revocations and turns in any order, a revocation also where a turn is overdue. The epoch issued at is never more than two above the floor's, and once a turn was taken no credential stands that was issued two periods ago."
	1 to: 40 do: [ :seed | | random issuer last |
		journal := OrderedCollection new.
		reading := 0.
		random := Random seed: seed.
		issuer := self begun.
		1 to: 24 do: [ :step | | act |
			act := random nextInt: 4.
			act = 1 ifTrue: [ reading := reading + 45 ].
			act = 2 ifTrue: [ issuer turnEpochs ].
			act > 2 ifTrue: [
				issuer revoke: (self on: issuer enrolled: 'node-' , seed printString , '-' , step printString) caller: 'ops' utf8Encoded key: { step } asByteArray ].
			self assert: issuer epoch - issuer floor epoch <= 2 description: 'seed ' , seed printString , ', step ' , step printString , ': more than three epochs stand' ].
		issuer turnEpochs.
		reading := reading + 100.
		issuer turnEpochs.
		reading := reading + 100.
		last := issuer epoch.
		issuer turnEpochs.
		self assert: issuer floor epoch equals: last ]
]

{ #category : #tests }
TesseraIssuerRecordsTest >> testARotationIsHeldToTheBound [
	"§6.5.3, 'The size of a floor statement' and 'The floor''s list', with a bound of 4: a rotation that revokes two credentials where one place is left forces the floor up, after an epoch of its own where those revoked at the present one fill the list. The list never passes the bound, and the credential issued stands, at the current epoch."
	| var issuer var order var signed node ops |
	issuer := self begun.
	ops := 'ops' utf8Encoded.
	node := self machine: 'node-1'.
	self on: issuer enrolled: 'node-1'.
	self assert: (issuer prepareRiseFor: node) equals: false.
	{ 'old-1'. 'old-2' } do: [ :each | issuer revoke: (self on: issuer enrolled: each) caller: ops key: each utf8Encoded ].
	self assert: { issuer epoch. issuer floor epoch } equals: #(2 1) asArray.
	issuer renew: node over: (self key: 'node-1').
	{ 'old-3'. 'old-4' } do: [ :each | issuer revoke: (self on: issuer enrolled: each) caller: ops key: each utf8Encoded ].
	self assert: issuer floor revoked size equals: 4.
	order := issuer order: node caller: ops key: #[1].
	signed := issuer rotate: (self rotationOf: 'node-1' from: 'node-1' to: 'node-1b' order: order).
	self assert: { issuer epoch. issuer floor epoch. issuer floor revoked size } equals: #(3 2 3) asArray.
	self assert: (TesseraCredential fromSigned: signed) epoch equals: 3.
	self deny: (issuer floor refuses: (TesseraCredential fromSigned: signed)).
	self assert: (self keyOf: signed) equals: (self key: 'node-1b').
	self setUp.
	issuer := self begun.
	issuer period: 100 bound: 8.
	self on: issuer enrolled: 'node-1'.
	{ 'old-1'. 'old-2' } do: [ :each | issuer revoke: (self on: issuer enrolled: each) caller: ops key: each utf8Encoded ].
	issuer period: 100 bound: 2.
	order := issuer order: node caller: ops key: #[1].
	self assert: (issuer prepareRiseFor: node).
	self assert: (issuer prepareRiseFor: node).
	self assert: { issuer epoch. issuer floor epoch } equals: #(2 1) asArray.
	signed := issuer rotate: (self rotationOf: 'node-1' from: 'node-1' to: 'node-1b' order: order).
	self assert: { issuer epoch. issuer floor epoch. issuer floor revoked size } equals: #(2 2 0) asArray.
	self assert: (TesseraCredential fromSigned: signed) epoch equals: 2
]

{ #category : #tests }
TesseraIssuerRecordsTest >> testAMachineThatRotatesInPlaceOfARenewalPutsOneOnTheList [
	"§6.5.3, 'The floor''s list': one revoked credential where the machine rotates in place of its renewal, two where it renewed at the current epoch before; without an order a renewal is a renewal."
	#(false true) do: [ :renewsBefore | | issuer node order kept |
		self setUp.
		issuer := self begun.
		node := self machine: 'node-1'.
		self on: issuer enrolled: 'node-1'.
		reading := 100.
		issuer turnEpochs.
		self assert: (issuer keep: node over: (self key: 'node-1')) isNil.
		order := issuer order: node caller: 'ops' utf8Encoded key: #[1].
		renewsBefore ifTrue: [ issuer renew: node over: (self key: 'node-1') ].
		kept := issuer keep: node over: (self key: 'node-1').
		self assert: (TesseraCredential fromSigned: kept first) epoch equals: (renewsBefore ifTrue: [ 2 ] ifFalse: [ 1 ]).
		self assert: (kept at: 2) equals: { order }.
		self assert: (issuer keep: node over: (self key: 'node-2')) isNil.
		issuer rotate: (self rotationOf: 'node-1' from: 'node-1' to: 'node-1b' order: order).
		self assert: issuer floor revoked size equals: (renewsBefore ifTrue: [ 2 ] ifFalse: [ 1 ]) ]
]

{ #category : #'tests - a new secret' }
TesseraIssuerRecordsTest >> testANewSecretRaisesTheNumberAlone [
	"§6.5.3, 'A new secret': one record of the journal raises the number of each enabled record, which keeps its roles, its certified key, its mark and its orders; one that is disabled keeps its number; nothing is revoked, and renewals go on."
	| issuer order floor count before standing |
	issuer := self begun.
	#('node-1' 'node-2' 'node-3') do: [ :each | self on: issuer enrolled: each ].
	self assert: issuer hasGivenSecrets.
	issuer provision: (self machine: 'node-4') roles: { self voter. self caller }.
	issuer enroll: (self machine: 'node-1') over: (self key: 'thief').
	issuer exclude: (self machine: 'node-3').
	order := issuer order: (self machine: 'node-1') caller: 'ops' utf8Encoded key: #[1].
	self assert: issuer machinesWithNewSecrets isEmpty.
	floor := issuer floor signed.
	count := journal size.
	before := issuer enrollmentOf: (self machine: 'node-1').
	standing := (issuer standingOf: (self machine: 'node-1')) first at: 4.
	issuer giveNewSecrets.
	self assert: journal size equals: count + 1.
	self assert: journal last = #(103) asArray.
	{ issuer. self replayed } do: [ :each |
		self assert: (#('node-1' 'node-2' 'node-3' 'node-4') collect: [ :name | (each enrollmentOf: (self machine: name)) provisioning ]) equals: #(2 2 1 2) asArray.
		self assert: (#('node-1' 'node-2' 'node-3' 'node-4') collect: [ :name | (each enrollmentOf: (self machine: name)) firstNumber ]) equals: #(1 1 1 1) asArray.
		self assert: (each machinesWithNewSecrets collect: [ :record | record machineId utf8Decoded ]) asArray equals: #('node-1' 'node-2' 'node-4') asArray.
		self assert: ((each enrollmentOf: (self machine: 'node-1')) over: before certifiedKey) provisioning equals: 2.
		self assert: (each enrollmentOf: (self machine: 'node-1')) certifiedKey equals: before certifiedKey.
		self assert: (TesseraTce encode: (each enrollmentOf: (self machine: 'node-1')) roles) equals: (TesseraTce encode: before roles).
		self assert: each contestedMachines asArray equals: { self machine: 'node-1' }.
		self assert: (each ordersOf: (self machine: 'node-1')) equals: { order }.
		self assert: (each enrollmentOf: (self machine: 'node-4')) certifiedKey isNil.
		self deny: (each enrollmentOf: (self machine: 'node-3')) isEnabled.
		self assert: each floor signed equals: floor.
		self assert: ((each standingOf: (self machine: 'node-1')) first at: 4) equals: standing.
		self deny: (each admits: (self machine: 'node-1') provisioning: 1).
		self assert: (each admits: (self machine: 'node-1') provisioning: 2) ].
	reading := 100.
	issuer turnEpochs.
	self assert: (TesseraCredential fromSigned: (issuer renew: (self machine: 'node-1') over: (self key: 'node-1')) first) epoch equals: 2.
	self assert: (self keyOf: (issuer rotate: (self rotationOf: 'node-1' number: 2 from: 'node-1' to: 'node-1b' order: order))) equals: (self key: 'node-1b').
	self assert: (issuer enroll: (self machine: 'node-4') over: (self key: 'node-4')) notNil.
	issuer giveNewSecrets.
	self assert: (issuer enrollmentOf: (self machine: 'node-4')) provisioning equals: 3.
	reading := 300.
	issuer turnEpochs; turnEpochs.
	self assert: (issuer provision: (self machine: 'node-3') roles: { self voter }) equals: 2.
	self assert: (issuer enrollmentOf: (self machine: 'node-3')) firstNumber equals: 2
]

{ #category : #'tests - a new secret' }
TesseraIssuerRecordsTest >> testTheFirstEnrollmentIsOfARecordWithoutAKey [
	"R9.5, check 6; §7.10, 'A lost master secret': who holds a copy of a new secret is refused over a key of its own, beside a credential that stands and at a lapse, over one that a rotation replaced, too, and the record is marked. An issuer that took the raised number for a new provisioning would certify the second party's key at the lapse."
	| issuer node order |
	issuer := self begun.
	node := self machine: 'node-1'.
	self on: issuer enrolled: 'node-1'.
	order := issuer order: node caller: 'ops' utf8Encoded key: #[1].
	issuer rotate: (self rotationOf: 'node-1' from: 'node-1' to: 'node-1b' order: order).
	issuer giveNewSecrets.
	#(#beside #lapsed) do: [ :when |
		when == #lapsed ifTrue: [
			[ (issuer standingOf: node) isEmpty ] whileFalse: [
				reading := reading + 100.
				issuer turnEpochs ] ].
		#('thief' 'node-1') do: [ :each |
			self assert: issuer contestedMachines isEmpty.
			self assert: (issuer enroll: node over: (self key: each)) isNil.
			self assert: issuer contestedMachines asArray equals: { node }.
			issuer clearMarkOf: node.
			self assert: (issuer rotate: (self rotationOf: 'node-1' number: 2 from: each to: 'thief-2' order: order)) isNil.
			self assert: issuer contestedMachines asArray equals: { node }.
			issuer clearMarkOf: node ] ].
	self assert: (self keyOf: (issuer enroll: node over: (self key: 'node-1b'))) equals: (self key: 'node-1b').
	self assert: issuer contestedMachines isEmpty
]

{ #category : #'tests - enrollment' }
TesseraIssuerRecordsTest >> testAnOldKeyIsRefusedUnderANewNumber [
	"§7.10, 'A renewal keeps the key': the machine is excluded, its credential revoked, and it is provisioned again. A request under the new number over the old key is refused before the floor has passed the old credential's epoch and after, and marks the record each time. The key that a rotation replaced at another machine is refused to a third machine's first enrollment. Each record holds one key, or none before its first enrollment, at every instant."
	| issuer node order |
	issuer := self begun.
	node := self machine: 'node-1'.
	issuer revoke: (self on: issuer enrolled: 'node-1') caller: 'ops' utf8Encoded key: #[1].
	self assert: (issuer provision: node roles: { self voter }) equals: 2.
	self assert: issuer floor epoch equals: 1.
	self assert: issuer contestedMachines isEmpty.
	self assert: (issuer enroll: node over: (self key: 'node-1')) isNil.
	self assert: issuer contestedMachines asArray equals: { node }.
	issuer clearMarkOf: node.
	#(100 200) do: [ :each |
		reading := each.
		issuer turnEpochs ].
	self assert: issuer floor epoch equals: 2.
	self assert: issuer floor revoked isEmpty.
	self assert: (issuer enroll: node over: (self key: 'node-1')) isNil.
	self assert: issuer contestedMachines asArray equals: { node }.
	issuer clearMarkOf: node.
	self assert: (issuer enrollmentOf: node) certifiedKey isNil.
	self assert: (self keyOf: (issuer enroll: node over: (self key: 'node-1b'))) equals: (self key: 'node-1b').

	self on: issuer enrolled: 'node-2'.
	order := issuer order: (self machine: 'node-2') caller: 'ops' utf8Encoded key: #[2].
	self assert: (self keyOf: (issuer rotate: (self rotationOf: 'node-2' from: 'node-2' to: 'node-2b' order: order))) equals: (self key: 'node-2b').
	issuer provision: (self machine: 'node-3') roles: { self voter }.
	#('node-2' 'node-2b' 'node-1' 'node-1b') do: [ :each |
		self assert: (issuer enroll: (self machine: 'node-3') over: (self key: each)) isNil.
		self assert: issuer contestedMachines asArray equals: { self machine: 'node-3' }.
		issuer clearMarkOf: (self machine: 'node-3') ].
	self assert: (issuer enroll: (self machine: 'node-3') over: (self key: 'node-3')) notNil
]

{ #category : #'tests - epochs' }
TesseraIssuerRecordsTest >> testThreeEpochsAfterAnEarlyAdvance [
	"§7.10, 'Three epochs', with a period of 100 and a bound of 4: a regular advance at 100; half of the list at 150 brings the next epoch early, and three stand. The floor rises at 200, a period after the first of them began, without an advance; the next advance comes at 250, a period after the early one, and the floor rises before it. A credential of the first epoch is refused after 200, one issued at the second just before it ended stands until 250, and none stands for longer than two periods. The floor's epochs are read off the journal, which has its rises before the epoch that follows."
	| issuer issued turns |
	issuer := self begun.
	self on: issuer enrolled: 'node-1'.
	#('old-1' 'old-2') do: [ :each | self on: issuer enrolled: each ].
	issued := Dictionary new.
	issued at: 1 put: 0.
	turns := [ :at |
		reading := at.
		issuer turnEpochs.
		issued at: issuer epoch ifAbsentPut: [ at ].
		(issuer standingOf: (self machine: 'node-1')) do: [ :each |
			self assert: at - (issued at: (each at: 2)) < 200 ].
		self assert: issuer epoch - issuer floor epoch <= 2.
		issuer renew: (self machine: 'node-1') over: (self key: 'node-1').
		{ issuer floor epoch. issuer epoch } ].
	self assert: (turns value: 99) equals: #(1 1) asArray.
	self assert: (turns value: 100) equals: #(1 2) asArray.
	reading := 150.
	#('old-1' 'old-2') do: [ :each |
		issuer revoke: ((issuer standingOf: (self machine: each)) first first) caller: 'ops' utf8Encoded key: each utf8Encoded ].
	issued at: 3 put: 150.
	self assert: { issuer floor epoch. issuer epoch } equals: #(1 3) asArray.
	self assert: (turns value: 199) equals: #(1 3) asArray.
	self assert: (issuer standingOf: (self machine: 'node-1')) size equals: 3.
	self assert: (turns value: 200) equals: #(2 3) asArray.
	self assert: (turns value: 249) equals: #(2 3) asArray.
	self assert: (turns value: 250) equals: #(3 4) asArray.
	self assert: (turns value: 349) equals: #(3 4) asArray.
	self assert: (turns value: 350) equals: #(4 5) asArray.
	self assert: ((journal select: [ :each | #(99 100) includes: each first ]) collect: [ :each | each first ]) asArray equals: #(99 99 100 100 99 100 99) asArray
]
