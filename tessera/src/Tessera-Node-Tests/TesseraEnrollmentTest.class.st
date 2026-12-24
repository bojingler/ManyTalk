"Machines that ask the identity authority for their credential over loopback connections (TESSERA §6.5.3, 'Enrollment' and 'Renewal'; edition 17 R9.5; TM7's slice 7f): the authority's loop (TesseraAuthorityLoop, its desk TesseraIssuerDesk) and the machines' connections stepped in turn in one process, under TesseraDigestSuite, whose names are keys and secrets.

The cases: a machine enrolls and opens a channel at once; an answer that was lost is given again; a request for an unknown machine, under a wrong number or over a wrong secret gets nothing back and marks nothing; a second holder of a secret is refused, and the operator told once; a port other than the authority's, and an authority without the enrollment master secret, certify nobody; a renewal at the same epoch is the same credential, and at a new one another over the same key; which key pair a machine asks for; and what a process does without its operator (TesseraCredentialKeeper): it enrolls, renews, enrolls again where the issuer or a floor refuses it, and starts while the authority is down. What they share with the cases of a rising floor is in my superclass."
Class {
	#name : #TesseraEnrollmentTest,
	#superclass : #TesseraIssuerTestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #tests }
TesseraEnrollmentTest >> testAMachineEnrollsAndOpensAChannel [
	"§6.5.3, 'Enrollment', steps 1 to 4: no credential is presented, one connection carries the request and the answer, and the credential opens a channel at once."
	| store link |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	self deny: store isCertified.
	link := self ask: store.
	self assert: link isDone description: link failure printString.
	self assert: store isCertified.
	self assert: store trust floor signed equals: authority issuer floor signed.
	self assert: (self channelOf: store) channel peer machineId equals: TesseraTestDeployment authorityMachine.
	self assert: loop connections openCount equals: 1.
	self assert: lines isEmpty
]

{ #category : #tests }
TesseraEnrollmentTest >> testALostAnswerIsGivenAgain [
	"§6.5.3: a request that is repeated because its answer was lost is answered with the same credential while the epoch is the same."
	| store connections link first |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	connections := self connectionsOf: store.
	link := connections askAt: port millis: 2000 with: [ :exporter | store enrollmentOver: exporter ].
	all remove: connections.
	self stepUntil: [
		link isClosed ifFalse: [ link isDone ifFalse: [ self sendOnly: link ] ].
		(self standingOf: 'node-4') = 1 ].
	connections close.
	self deny: store isCertified.
	first := (authority issuer standingOf: 'node-4' utf8Encoded) first at: 4.
	self assert: (self ask: store) isDone.
	self assert: store trust credential signed equals: first.
	self assert: (self standingOf: 'node-4') equals: 1
]

{ #category : #helpers }
TesseraEnrollmentTest >> sendOnly: aLink [
	"Move aLink on until its request is sent, and never read an answer."
	aLink peerMachine isNil ifTrue: [ ^ self ].
	aLink socket isSecured ifFalse: [ ^ self ].
	aLink socket available = 0 ifTrue: [ (authority issuer standingOf: 'node-4' utf8Encoded) isEmpty ifTrue: [ aLink arrived. aLink stepAt: 0 ] ]
]

{ #category : #tests }
TesseraEnrollmentTest >> testWhatIsRefusedGetsNothing [
	"§6.5.3, 'The issuer grants a request only if': an unknown machine, another provisioning number, and a code under another secret. The connection ends without a byte, and a request whose code fails marks nothing."
	| unknown early other link |
	unknown := self storeOf: 'node-9' number: 1.
	self expect: 'node-4'.
	early := self storeOf: 'node-4' number: 2.
	other := self storeOf: 'node-4' number: 1.
	self deny: (self ask: unknown) isDone.
	self deny: (self ask: early) isDone.
	link := (self connectionsOf: other) askAt: port millis: 2000 with: [ :exporter |
		(TesseraKeyAsking for: other trust provisioning: 1 secret: 'another secret' at: TesseraTestDeployment authorityMachine exporter: exporter)
			toEnroll: other keyToEnroll;
			yourself ].
	self stepUntil: [ link isClosed ].
	self deny: link isDone.
	{ unknown. early. other } do: [ :each | self assert: each trust floor isNil ].
	self assert: (self standingOf: 'node-4') equals: 0.
	self assert: authority contestedMachines isEmpty.
	self assert: lines isEmpty.
	self assert: (self ask: other) isDone
]

{ #category : #tests }
TesseraEnrollmentTest >> testASecondHolderOfASecretIsRefusedAndTold [
	"§6.5.3, 'A certified key' and 'What the issuer marks': after the first enrollment the secret alone yields nothing, the record is marked, and the operator told once; the machine itself goes on."
	| store thief |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	self assert: (self ask: store) isDone.
	thief := self storeOf: 'node-4' number: 1.
	thief makeKey.
	thief makeKey.
	self assert: thief keyToEnroll equals: 'node-4.2'.
	self deny: (self ask: thief) isDone.
	self assert: lines size equals: 1.
	self assert: (lines first includesSubstring: 'node-4').
	self deny: (self ask: thief) isDone.
	self assert: lines size equals: 1.
	self assert: (self ask: store) isDone.
	self assert: (self standingOf: 'node-4') equals: 1.
	authority issuer clearMarkOf: 'node-4' utf8Encoded.
	self deny: (self ask: thief) isDone.
	self assert: lines size equals: 2
]

{ #category : #tests }
TesseraEnrollmentTest >> testOnlyTheAuthorityWithItsSecretCertifies [
	"A voter's port takes no request for a key; an authority that has lost its enrollment master secret refuses every one, while what stands goes on standing (§6.5.3, 'The enrollment record')."
	| store voter door later |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	self assert: (self ask: store) isDone.
	voter := self connectionsOf: store.
	door := voter listenOn: 0 admitting: [ :context | true ] whenOpen: nil.
	self expect: 'node-5'.
	later := self storeOf: 'node-5' number: 1.
	self deny: (self ask: later at: door) isDone.
	loop connections close.
	self serve: [ :each | each ].
	self deny: (self ask: later) isDone.
	self assert: (self channelOf: store) isOpen
]

{ #category : #tests }
TesseraEnrollmentTest >> testARenewalKeepsTheKey [
	"§6.5.3, 'Renewal': asked on a channel under a credential that stands, over the key of that credential; the same again at the same epoch, another at the next."
	| store link before answer next |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	self assert: (self ask: store) isDone.
	link := self channelOf: store.
	before := store trust credential.
	answer := self renewOn: link.
	self assert: answer first equals: #renewed.
	self assert: ((answer at: 2) at: 4) isEmpty.
	self deny: (store trust takeRenewal: (answer at: 2)).
	self assert: store trust credential signed equals: before signed.
	self turnEpoch.
	next := self renewOn: link.
	self assert: (store trust takeRenewal: (next at: 2)).
	self assert: store trust credential epoch > before epoch.
	self assert: store trust credential publicKey equals: before publicKey.
	self assert: store isCertified
]

{ #category : #tests }
TesseraEnrollmentTest >> testWhichKeyIsAskedFor [
	"§6.5.3, 'Enrollment', step 1, and 'What enrollment does not open': one pair until the first enrollment, then the certified one, though a further pair was made; under a higher provisioning number a new one."
	| store first |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	first := store keyToEnroll.
	self assert: store keyToEnroll equals: first.
	self assert: (self ask: store) isDone.
	store makeKey.
	self assert: store keyToEnroll equals: first.
	self provision: store as: 'node-4' number: 2.
	self deny: store keyToEnroll = first.
	self assert: store secretName equals: 'node-4.p2'
]

{ #category : #tests }
TesseraEnrollmentTest >> testAKeeperEnrollsThenRenews [
	"A machine without a credential enrolls; asked again it renews, and holds the credential of the next epoch, over the key it had; each on a connection that is closed after its answer."
	| store keeper key |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	keeper := self keeperOf: store.
	self stepUntil: [ keeper step. keeper isSettled ].
	self assert: store trust credential epoch equals: 1.
	key := store trust credential publicKey.
	self turnEpoch.
	50 timesRepeat: [ loop pass. keeper connections step. keeper step ].
	self assert: store trust credential epoch equals: 1.
	keeper renewSoon.
	self stepUntil: [ keeper step. store trust credential epoch = 2 ].
	self assert: store trust credential publicKey equals: key.
	self stepUntil: [ loop connections openCount = 0 ].
	self assert: lines isEmpty
]

{ #category : #tests }
TesseraEnrollmentTest >> testAKeeperEnrollsAgainWhereTheIssuerRefusesIt [
	"A machine that was away for two epochs believes that its credential stands. The issuer ends its opening without a word, and it enrolls again, over the key it has; the answer brings the newest floor. So does a machine that a floor told first."
	| store keeper key |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	keeper := self keeperOf: store.
	self stepUntil: [ keeper step. keeper isSettled ].
	key := store trust credential publicKey.
	self turnEpoch; turnEpoch.
	self assert: store isCertified.
	keeper renewSoon.
	self stepUntil: [ keeper step. store trust credential epoch = 3 ].
	self assert: store trust credential publicKey equals: key.
	self assert: store trust floor signed equals: authority issuer floor signed.
	self assert: lines size equals: 1.
	self turnEpoch; turnEpoch.
	store trust meetFloor: authority issuer floor signed issuer: store trust issuer.
	self deny: store isCertified.
	keeper renewSoon.
	self stepUntil: [ keeper step. store isCertified ].
	self assert: store trust credential epoch equals: 5.
	self assert: store trust credential publicKey equals: key.
	self assert: authority contestedMachines isEmpty
]

{ #category : #tests }
TesseraEnrollmentTest >> testAProcessStartsWithWhatItsMachineHolds [
	"While the authority is down, a machine that holds a credential that stands begins after one attempt (§7.2 L2397)."
	| store keeper |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	self assert: (self ask: store) isDone.
	loop connections close.
	keeper := self keeperOf: store.
	keeper settle.
	self assert: store isCertified.
	self assert: lines size equals: 1
]
