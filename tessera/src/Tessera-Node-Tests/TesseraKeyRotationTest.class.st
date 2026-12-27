"Machines that change their key pair while they run (TESSERA §6.5.3, 'Key rotation' 1 to 7, 'What key rotation keeps' and 'answers'; §7.10, 'Key rotation'; edition 18 R9.6; TM7's slice 7h), in one process over loopback connections stepped in turn (TesseraIssuerTestCase). The issuer's judgments and its crashes are TesseraIssuerRecordsTest's, a request's checks TesseraIssuerDeskTest's; here a machine at work hears of an order, asks, loses the answer or stops, and goes on.

Each machine has a directory of keys of its own (TesseraKeyRingSuite), a trust store on a memory of its own whose process can stop before any record (TesseraTrustJournalProbe, startAgain:), and a keeper that stays (stayingKeeperOf:). away: takes it off the network, back: gives it back. assertOneKey:of: is what must hold at every end: the credential that the machine holds stands at the newest floor and at the current epoch, over the key that the issuer's record holds, the pair of which is the only one left; the machine enrolled once, at its beginning; and nobody was marked."
Class {
	#name : #TesseraKeyRotationTest,
	#superclass : #TesseraIssuerTestCase,
	#instVars : [ 'rings', 'journals', 'placed' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraKeyRotationTest >> act: aName argument: anArgument key: aKey on: aLink [
	"What the authority answers to an act asked for on aLink."
	| var payload |
	payload := nil.
	aLink write: (TesseraAuthorityWire actRequest: aName argument: anArgument key: aKey).
	self stepUntil: [ (payload := aLink nextPayload) notNil ].
	^ TesseraAuthorityWire answerFrom: payload
]

{ #category : #helpers }
TesseraKeyRotationTest >> assertOneKey: aKeeper of: aName [
	"My class comment says what this holds."
	| trust |
	trust := aKeeper trust.
	self deny: aKeeper store isRotating.
	self assert: aKeeper store isCertified.
	self deny: (authority issuer floor refuses: trust credential).
	self assert: trust credential epoch equals: authority epoch.
	self assert: trust credential publicKey = (authority issuer enrollmentOf: aName utf8Encoded) certifiedKey.
	self assert: (rings at: aName) asArray equals: { trust keyName }.
	self assert: (self issued: 1 to: aName) equals: 1.
	self assert: authority contestedMachines isEmpty
]

{ #category : #helpers }
TesseraKeyRotationTest >> away: aKeeper [
	"Its machine is off the network: nothing that it sent or is sent arrives."
	keepers remove: aKeeper.
	all remove: aKeeper connections
]

{ #category : #helpers }
TesseraKeyRotationTest >> back: aKeeper [
	keepers add: aKeeper.
	all add: aKeeper connections
]

{ #category : #helpers }
TesseraKeyRotationTest >> callerNamed: aName [
	"An open channel of a machine of that name, certified for the caller of that name."
	| store |
	self expect: aName roles: { TesseraTrustRecords caller: aName utf8Encoded }.
	store := self storeOf: aName number: 1.
	self assert: (self ask: store) isDone.
	^ self channelOf: store
]

{ #category : #helpers }
TesseraKeyRotationTest >> issued: aNumber to: aName [
	"How many credentials the issuer recorded for the machine that were issued so (1 by enrollment, 2 by renewal, 3 after a key rotation)."
	^ (authority journal records select: [ :each | each first = 94 and: [ (each at: 2) = aName utf8Encoded and: [ (each at: 3) = aNumber ] ] ]) size
]

{ #category : #helpers }
TesseraKeyRotationTest >> loseAnswerOf: aKeeper committed: aBoolean [
	"The connection on which its machine asks for another key ends, unknown to it, after the issuer made the transition and answered, or before the issuer read anything of it."
	| count var link |
	count := self rotations.
	TesseraTestDeployment until: [ false ] step: [
		(aBoolean not and: [ (aKeeper instVarNamed: 'asking') notNil ]) ifTrue: [ ^ (aKeeper instVarNamed: 'asking') close ].
		TesseraConnections wait: { loop connections } , all asArray millis: 5.
		loop pass.
		self rotations > count ifTrue: [
			link := aKeeper instVarNamed: 'asking'.
			^ link close ].
		all do: [ :each | each step ].
		keepers do: [ :each | each step ] ].
	self fail: 'no rotation was asked for'
]

{ #category : #helpers }
TesseraKeyRotationTest >> openStoreOf: aName [
	"The machine's trust store as a start finds it."
	| journal |
	journal := journals at: aName ifAbsent: [ nil ].
	journals at: aName put: (journal isNil
		ifTrue: [ TesseraTrustJournalProbe on: (TesseraMemoryStore node: 0 quota: 4000000) incarnation: 1 ]
		ifFalse: [ TesseraTrustJournalProbe on: journal store incarnation: journal incarnation + 1 ]).
	^ TesseraTrustStore on: (journals at: aName) suite: (TesseraKeyRingSuite over: (rings at: aName ifAbsentPut: [ Set new ]))
]

{ #category : #helpers }
TesseraKeyRotationTest >> order: aName [
	"An operator's order for the machine, which hears of it where it stays; its identifier."
	| order |
	placed := placed + 1.
	order := authority issuer order: aName utf8Encoded caller: 'ops' utf8Encoded key: placed printString utf8Encoded.
	loop tellOrdersTo: aName utf8Encoded.
	^ order
]

{ #category : #helpers }
TesseraKeyRotationTest >> rotations [
	"How many transitions of a key rotation the issuer recorded."
	^ (authority journal records select: [ :each | each first = 95 ]) size
]

{ #category : #helpers }
TesseraKeyRotationTest >> rounds: aCount [
	"So many rounds of everybody, whatever comes of them."
	aCount timesRepeat: [
		loop pass.
		all do: [ :each | each step ].
		keepers do: [ :each | each step ] ]
]

{ #category : #running }
TesseraKeyRotationTest >> setUp [
	super setUp.
	rings := Dictionary new.
	journals := Dictionary new.
	placed := 0.
	authority obeying: #('ops')
]

{ #category : #helpers }
TesseraKeyRotationTest >> startAgain: aKeeper of: aName [
	"The process of its machine stops as it is, and starts again over what it had recorded; the new keeper."
	| next |
	(keepers includes: aKeeper) ifTrue: [ self away: aKeeper ].
	aKeeper connections close.
	(journals at: aName) detach.
	next := self keeperOf: (self openStoreOf: aName).
	next staying: true.
	keepers add: next.
	^ next
]

{ #category : #helpers }
TesseraKeyRotationTest >> storeOf: aName number: aNumber [
	| store |
	store := self openStoreOf: aName.
	self provision: store as: aName number: aNumber.
	^ store
]

{ #category : #helpers }
TesseraKeyRotationTest >> untilOneKey: aKeeper of: aName [
	"Everybody goes on until no order for the machine is unused, it has its answer, stays again, and holds a credential at the current epoch; then assertOneKey:of:."
	self stepUntil: [ (authority issuer ordersOf: aName utf8Encoded) isEmpty and: [ aKeeper store isRotating not and: [ aKeeper isStaying and: [ aKeeper trust credential epoch = authority epoch and: [ aKeeper store hasRetiredKeys not ] ] ] ] ].
	self assertOneKey: aKeeper of: aName
]

{ #category : #tests }
TesseraKeyRotationTest >> testAVoterRotatesOnAnOrder [
	"§7.10, 'A rotation': the order is a keyed request of a caller that the deployment authorized, recorded once however often it is asked for. The machine that stays on its channel hears of it at once, and the issuer makes one transition: every credential that stood revoked, the new key certified, a floor of the next sequence, the order used. The old pair is destroyed, the machine is back on its channel, and another machine holds the floor."
	| first other operator stranger before answer order sequence orders |
	first := self stayingKeeperOf: 'node-4'.
	other := self stayingKeeperOf: 'node-5'.
	operator := self callerNamed: 'ops'.
	stranger := self callerNamed: 'eve'.
	before := first trust credential.
	sequence := authority issuer floor sequence.
	self away: first.
	self assert: (self act: #order argument: 'node-4' utf8Encoded key: #[1] on: stranger) first equals: #refused.
	self assert: (self act: #order argument: 'node-9' utf8Encoded key: #[1] on: operator) first equals: #refused.
	self assert: (authority issuer ordersOf: 'node-4' utf8Encoded) isEmpty.
	answer := self act: #order argument: 'node-4' utf8Encoded key: #[1] on: operator.
	self assert: ((answer at: 2) at: 10) size equals: 1.
	order := ((answer at: 2) at: 10) first.
	self assert: ((self act: #order argument: 'node-4' utf8Encoded key: #[1] on: operator) at: 2) = (answer at: 2).
	self assert: (self act: #order argument: 'node-5' utf8Encoded key: #[1] on: operator) first equals: #refused.
	self assert: (authority issuer ordersOf: 'node-5' utf8Encoded) isEmpty.
	self back: first.
	self stepUntil: [ self rotations = 1 ].
	self untilOneKey: first of: 'node-4'.
	self deny: first trust credential publicKey = before publicKey.
	self assert: authority issuer floor sequence equals: sequence + 1.
	self assert: (authority issuer floor revoked asArray = { before identity }).
	self assert: ((authority issuer standingOf: 'node-4' utf8Encoded) collect: [ :each | each at: 5 ]) asArray equals: #(3) asArray.
	self assert: (authority issuer enrollmentOf: 'node-4' utf8Encoded) provisioning equals: 1.
	orders := authority journal records select: [ :each | each first = 97 ].
	self assert: orders size equals: 1.
	self assert: (orders first copyFrom: 2 to: 5) asArray = { order. 'node-4' utf8Encoded. 'ops' utf8Encoded. #[1] }.
	self stepUntil: [ other trust floor refuses: before ].
	self assert: other isStaying.
	self assert: lines asArray equals: { 'this machine''s key was changed on the order ' , (TesseraTce hexOf: order) }.
	self assert: (self act: #order argument: 'node-4' utf8Encoded key: #[1] on: operator) first equals: #account.
	self rounds: 30.
	self assert: self rotations equals: 1.
	self assertOneKey: first of: 'node-4'
]

{ #category : #tests }
TesseraKeyRotationTest >> testAnOrderIsUsedAtTheRenewal [
	"§6.5.3, 'Key rotation' 2 and 3, 'The floor''s list': a machine that stays nowhere hears of the order when it renews, and rotates in place of the renewal, so that one revoked credential goes on the list. The attempt is over before a process that does not stay goes on (isSettled)."
	| store keeper key |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	keeper := self keeperOf: store.
	self stepUntil: [ keeper step. keeper isSettled ].
	key := store trust credential publicKey.
	self turnEpoch.
	self order: 'node-4'.
	self rounds: 20.
	self assert: self rotations equals: 0.
	self deny: keeper isDue.
	keeper renewSoon.
	self stepUntil: [ keeper step. keeper isSettled and: [ self rotations = 1 ] ].
	self deny: store trust credential publicKey = key.
	self assert: store trust credential epoch equals: 2.
	self assert: authority issuer floor revoked size equals: 1.
	self assert: (self issued: 2 to: 'node-4') equals: 0.
	self deny: keeper isDue.
	keeper step.
	self assertOneKey: keeper of: 'node-4'
]

{ #category : #tests }
TesseraKeyRotationTest >> testALostAnswerDecidesNothing [
	"§7.10, 'A lost answer': dropped after the transition was committed, and before the issuer read the request; the machine asks at once, after the floor has passed its old credential at the end of a period, and after a forced rise. It ends with a credential over the key that the record holds, by asking again and not by enrolling, one rotation is committed, and nobody is marked."
	loop waitForMachines: 1000.
	#(#atOnce #period #forced) do: [ :when |
		#(true false) do: [ :committed | | name keeper before count |
			name := 'node-' , when , '-' , committed printString.
			keeper := self stayingKeeperOf: name.
			before := keeper trust credential.
			count := self rotations.
			self order: name.
			self loseAnswerOf: keeper committed: committed.
			self assert: self rotations - count equals: (committed ifTrue: [ 1 ] ifFalse: [ 0 ]).
			self away: keeper.
			when == #period ifTrue: [ self turnEpoch; turnEpoch ].
			when == #forced ifTrue: [ [ authority issuer floor epoch > before epoch ] whileFalse: [ self revokeSpares: 1 ] ].
			self assert: keeper store isRotating.
			self assert: ((authority issuer floor refuses: before) = (committed or: [ when ~~ #atOnce ])).
			self back: keeper.
			self untilOneKey: keeper of: name.
			self assert: self rotations - count equals: 1.
			self deny: keeper trust credential publicKey = before publicKey.
			self away: keeper ] ]
]

{ #category : #tests }
TesseraKeyRotationTest >> testAnOrderWithdrawnBeforeTheMachineAsksAgain [
	"§7.10, 'A lost answer', of a request that did not commit: the answer is a credential over the old key, nothing is revoked, and the new pair is of no use. The machine asks no more on that order, though an older word of the issuer's names it still."
	| keeper before order operator |
	keeper := self stayingKeeperOf: 'node-4'.
	operator := self callerNamed: 'ops'.
	before := keeper trust credential.
	order := self order: 'node-4'.
	self loseAnswerOf: keeper committed: false.
	self away: keeper.
	self act: #order argument: 'ops' utf8Encoded key: #[1] on: operator.
	self assert: (self act: #withdraw argument: order key: #[1] on: operator) first equals: #refused.
	self assert: (authority issuer ordersOf: 'node-4' utf8Encoded) asArray equals: { order }.
	self assert: ((self act: #withdraw argument: order key: order on: operator) at: 2) first = 'node-4' utf8Encoded.
	self assert: (self act: #withdraw argument: order key: order on: operator) first equals: #account.
	self assert: (self act: #withdraw argument: order key: #[2] on: operator) first equals: #refused.
	self back: keeper.
	self untilOneKey: keeper of: 'node-4'.
	self assert: keeper trust credential signed equals: before signed.
	self assert: authority issuer floor revoked asArray isEmpty.
	self assert: lines last equals: 'this machine''s key stays as it was: no rotation is made on the order ' , (TesseraTce hexOf: order).
	keeper instVarNamed: 'orders' put: { order }.
	self rounds: 30.
	self assert: self rotations equals: 0.
	self deny: keeper store isRotating
]

{ #category : #tests }
TesseraKeyRotationTest >> testAStopBeforeAnyRecordLosesNoKey [
	"§6.5.3, 'Key rotation' 3 and 7: the machine's process stops before its first record after the order, its second and so on, and starts again. It asks with the same order and the same two keys; whatever the issuer had done by then, one rotation is made, and the machine never enrolls."
	| var number var stopped |
	number := 0.
	stopped := true.
	[ stopped ] whileTrue: [ | name var keeper key var pairs |
		number := number + 1.
		name := 'node-1' , number printString.
		keeper := self stayingKeeperOf: name.
		key := keeper trust credential publicKey.
		(journals at: name) limit: (journals at: name) size + number - 1.
		self order: name.
		stopped := [
			self stepUntil: [ self rotations = number and: [ keeper isStaying and: [ keeper store isRotating not ] ] ].
			false ] on: TesseraAuthorityUnavailable do: [ :e | e return: true ].
		stopped ifTrue: [
			pairs := (rings at: name) size.
			keeper := self startAgain: keeper of: name ].
		number = 1 ifTrue: [
			"Made and not recorded: nothing was asked for over it, and its name is passed over."
			self assert: pairs equals: 2.
			(rings at: name) remove: name , '.2' ].
		self untilOneKey: keeper of: name.
		self assert: self rotations equals: number.
		self deny: keeper trust credential publicKey = key.
		self away: keeper ].
	"The new pair with its order, the floor, the credential."
	self assert: number equals: 4
]

{ #category : #tests }
TesseraKeyRotationTest >> testTheOldPairIsDestroyedOnceItIsOutOfUse [
	"§6.5.3, 'Key rotation' 6: not while another Task of the process may still sign with it (TesseraSharedTrust), and at the next start where a stop came first."
	| var keeper shared theirs old |
	keeper := self stayingKeeperOf: 'node-4'.
	shared := TesseraSharedTrust of: keeper trust.
	theirs := TesseraSharedTrust task: shared ends suite: keeper trust suite.
	keeper destroyWhen: [ shared isTaken ].
	old := keeper trust keyName.
	self assert: shared isTaken.
	self order: 'node-4'.
	self stepUntil: [ keeper isStaying and: [ self rotations = 1 and: [ keeper store isRotating not ] ] ].
	self rounds: 10.
	self assert: ((rings at: 'node-4') includes: old).
	shared step.
	self rounds: 10.
	self assert: ((rings at: 'node-4') includes: old).
	(theirs at: 2) value.
	self assert: theirs first keyName equals: keeper trust keyName.
	self rounds: 2.
	self deny: ((rings at: 'node-4') includes: old).
	self assertOneKey: keeper of: 'node-4'.
	keeper destroyWhen: [ false ].
	self order: 'node-4'.
	self stepUntil: [ keeper isStaying and: [ self rotations = 2 and: [ keeper store isRotating not ] ] ].
	self assert: (rings at: 'node-4') size equals: 2.
	keeper := self startAgain: keeper of: 'node-4'.
	self untilOneKey: keeper of: 'node-4'
]

{ #category : #tests }
TesseraKeyRotationTest >> testAMachineWithoutItsSecretStaysAsItIs [
	"§6.5.3, 'Key rotation' 3: the request carries a code under the enrollment secret. A machine that holds none makes no pair and asks for nothing; its operator is told once, the order stays unused, and the renewals go on."
	| keeper before |
	keeper := self stayingKeeperOf: 'node-4'.
	before := keeper trust credential.
	(rings at: 'node-4') add: #secretless.
	self order: 'node-4'.
	self stepUntil: [ lines notEmpty ].
	self turnEpoch.
	self stepUntil: [ keeper isStaying and: [ keeper trust credential epoch = 2 ] ].
	self rounds: 30.
	self assert: lines size equals: 1.
	self assert: (lines first includesSubstring: 'it holds no enrollment secret node-4.p1').
	self assert: (rings at: 'node-4') size equals: 2.
	self assert: keeper trust credential publicKey equals: before publicKey.
	self assert: (authority issuer ordersOf: 'node-4' utf8Encoded) size equals: 1.
	self assert: self rotations equals: 0
]

{ #category : #helpers }
TesseraKeyRotationTest >> revokeSpares: aCount [
	"So many machines that never come are revoked, as an operator's act has it, where a floor lists two: the epoch advances early at one, and one more than two raise the floor."
	| ids |
	ids := (1 to: aCount) collect: [ :each | | given |
		placed := placed + 1.
		given := authority admit: ('spare-' , placed printString) utf8Encoded over: (self suite publicKeyOf: 'spare-' , placed printString) roles: { self voter }.
		(TesseraCredential fromSigned: (given at: 3)) identity ].
	authority issuer period: TesseraProfile credentialRotationMicros bound: 2.
	ids do: [ :each |
		authority raisesFloorBy: { #revoke. each. each } caller: 'ops' utf8Encoded.
		authority revoke: each caller: 'ops' utf8Encoded key: each ]
]

{ #category : #helpers }
TesseraKeyRotationTest >> as: aTrust secret: aSecretName ask: aBlock [
	"as:number:secret:ask: under the first number of a machine."
	^ self as: aTrust number: 1 secret: aSecretName ask: aBlock
]

{ #category : #helpers }
TesseraKeyRotationTest >> as: aTrust number: aNumber secret: aSecretName ask: aBlock [
	"A party that holds what aTrust shows, and the secret of that name, asks under aNumber for a key to be certified as aBlock tells the asking; whether it was answered."
	| made link |
	made := TesseraConnections trust: aTrust.
	all add: made.
	link := made askAt: port millis: 2000 with: [ :exporter | | asking |
		asking := TesseraKeyAsking for: aTrust provisioning: aNumber secret: aSecretName at: TesseraTestDeployment authorityMachine exporter: exporter.
		aBlock value: asking.
		asking ].
	self stepUntil: [ link isClosed ].
	all remove: made.
	^ link isDone
]

{ #category : #helpers }
TesseraKeyRotationTest >> copyOf: aKeeper named: aName [
	"What a second party trusts and shows that has a copy of the machine's credential and private keys, and a pair of its own, named theirs."
	| ring trust |
	ring := (rings at: aName) copy.
	ring add: 'theirs'.
	trust := TesseraMachineTrust suite: (TesseraKeyRingSuite over: ring) facts: aKeeper trust facts.
	trust recorder: nil.
	^ trust
]

{ #category : #helpers }
TesseraKeyRotationTest >> openingOf: aTrust [
	"A link on which a machine that shows what aTrust does asks the authority for a channel, open or refused."
	| made link |
	made := TesseraConnections trust: aTrust.
	all add: made.
	link := made
		connectTo: TesseraTestDeployment authorityMachine
		port: port
		role: self voter
		peerRole: TesseraTrustRecords identityAuthority
		millis: 2000.
	self stepUntil: [ link isOpen or: [ link isClosed ] ].
	^ link
]

{ #category : #tests }
TesseraKeyRotationTest >> testASuspectedKeyIsAnsweredInBand [
	"§7.10, 'A suspected key, in band': a second party has a copy of the voter's private key and not its secret. It opens channels until the voter has rotated, with no act beyond the order; then its channel ends and it opens none. What it asks for is refused on its code, before and after, and marks nobody."
	| keeper thief link order guess |
	keeper := self stayingKeeperOf: 'node-4'.
	self away: keeper.
	thief := self copyOf: keeper named: 'node-4'.
	link := self openingOf: thief.
	self assert: link isOpen.
	order := self order: 'node-4'.
	guess := [
		self deny: (self as: thief secret: 'a guess' ask: [ :asking | asking toRotateFrom: 'node-4' to: 'theirs' order: order ]).
		self deny: (self as: thief secret: 'a guess' ask: [ :asking | asking toEnroll: 'node-4' ]) ].
	guess value.
	self assert: self rotations equals: 0.
	self assert: link isOpen.
	self back: keeper.
	self untilOneKey: keeper of: 'node-4'.
	self assert: self rotations equals: 1.
	self stepUntil: [ link isClosed or: [ (link tesseraPull: 1) = #closed ] ].
	guess value.
	self assert: (self openingOf: (self copyOf: keeper named: 'node-4')) isOpen.
	self deny: (self openingOf: thief) isOpen.
	self assert: self rotations equals: 1.
	self assertOneKey: keeper of: 'node-4'
]

{ #category : #tests }
TesseraKeyRotationTest >> testAKeyAndItsSecretTogether [
	"§7.10, 'A key and its secret together': who asks first holds the identity, and the other's refusal sets the mark. Where that is the voter, it goes on. Where it is the second party, the voter is refused and never enrolls over either key, until an operator excludes the machine and provisions it again, which ends its rotation."
	#(true false) do: [ :voterFirst | | name keeper thief order |
		name := voterFirst ifTrue: [ 'node-4' ] ifFalse: [ 'node-5' ].
		keeper := self stayingKeeperOf: name.
		thief := self copyOf: keeper named: name.
		self away: keeper.
		order := self order: name.
		voterFirst ifTrue: [
			self back: keeper.
			self untilOneKey: keeper of: name ].
		self assert: (self as: thief secret: name , '.p1' ask: [ :asking | asking toRotateFrom: name to: 'theirs' order: order ]) equals: voterFirst not.
		voterFirst
			ifTrue: [
				self assert: authority contestedMachines asArray equals: { name utf8Encoded }.
				self rounds: 20.
				self assert: keeper isStaying.
				self assert: keeper store isCertified ]
			ifFalse: [ | secret identity |
				self back: keeper.
				self stepUntil: [ authority contestedMachines size = 2 ].
				self rounds: 50.
				self assert: keeper store isRotating.
				self assert: (authority issuer enrollmentOf: name utf8Encoded) certifiedKey = (self suite publicKeyOf: 'theirs').
				self assert: (self issued: 1 to: name) equals: 1.
				secret := keeper store rotation at: 3.
				identity := (authority issuer standingOf: name utf8Encoded) first first.
				authority revoke: identity caller: 'ops' utf8Encoded key: identity.
				self assert: (self expect: name) equals: 2.
				self provision: keeper store as: name number: 2.
				self deny: keeper store isRotating.
				self stepUntil: [ keeper isStaying and: [ keeper store isCertified ] ].
				self assert: (authority issuer enrollmentOf: name utf8Encoded) certifiedKey = keeper trust credential publicKey.
				self rounds: 5.
				self deny: ((rings at: name) includes: secret) ] ].
	self assert: self rotations equals: 2
]

{ #category : #tests }
TesseraKeyRotationTest >> testAReplacedKeyAtALapse [
	"§7.10, 'A replaced key at a lapse': once the floor has passed the voter's new credential, the replaced key is refused with the secret, to enroll and to rotate, and the record marked. The voter comes back and enrolls over its new key, with no act of an operator."
	| keeper thief order key |
	keeper := self stayingKeeperOf: 'node-4'.
	thief := self copyOf: keeper named: 'node-4'.
	order := self order: 'node-4'.
	self untilOneKey: keeper of: 'node-4'.
	key := keeper trust credential publicKey.
	self away: keeper.
	self turnEpoch; turnEpoch.
	self assert: (self standingOf: 'node-4') equals: 0.
	self deny: (self as: thief secret: 'node-4.p1' ask: [ :asking | asking toEnroll: 'node-4' ]).
	self assert: authority contestedMachines asArray equals: { 'node-4' utf8Encoded }.
	authority issuer clearMarkOf: 'node-4' utf8Encoded.
	self deny: (self as: thief secret: 'node-4.p1' ask: [ :asking | asking toRotateFrom: 'node-4' to: 'theirs' order: order ]).
	self assert: authority contestedMachines asArray equals: { 'node-4' utf8Encoded }.
	self assert: self rotations equals: 1.
	self back: keeper.
	self stepUntil: [ keeper isStaying and: [ keeper trust credential epoch = authority epoch ] ].
	self assert: keeper trust credential publicKey equals: key.
	self assert: keeper store isCertified.
	self assert: (self issued: 1 to: 'node-4') equals: 2
]

{ #category : #tests }
TesseraKeyRotationTest >> testARotationThatRaisesTheFloorWaitsForThoseInReach [
	"§6.5.3, 'The size of a floor statement' and 'The floor''s list': a rotation is held to the bound as a revocation is. While another machine in reach has not taken its credential at the newest epoch, the request ends without an answer and nothing is recorded; the machine keeps both pairs and asks again. Then the floor rises, and nobody has to enroll."
	| first other |
	first := self stayingKeeperOf: 'node-4'.
	other := self stayingKeeperOf: 'node-5'.
	self away: other.
	self revokeSpares: 2.
	self assert: authority issuer floor revoked size equals: 2.
	self order: 'node-4'.
	self stepUntil: [ lines notEmpty ].
	self rounds: 100.
	self assert: self rotations equals: 0.
	self assert: first store isRotating.
	self assert: authority issuer floor epoch equals: 1.
	self assert: first store isCertified.
	self assert: (lines allSatisfy: [ :each | each includesSubstring: 'is not changed yet' ]).
	self back: other.
	self untilOneKey: first of: 'node-4'.
	self stepUntil: [ other isStaying and: [ other trust floor epoch = authority issuer floor epoch and: [ other trust credential epoch = authority epoch ] ] ].
	self assert: authority issuer floor epoch >= 2.
	self assert: authority issuer floor revoked size <= 2.
	self assertOneKey: other of: 'node-5'.
	self assert: self rotations equals: 1
]

{ #category : #tests }
TesseraKeyRotationTest >> testTheFleetRotates [
	"§7.10, 'A rotation of the fleet', of five machines at once where a floor lists four: each ends with a key of its own making, none is provisioned or enrolls again, and no floor lists more than the bound, though the epoch advances early and the floor is forced up on the way. The run prints the two numbers that the report gives."
	| names fleet keys floors early |
	names := (4 to: 8) collect: [ :each | 'node-' , each printString ].
	fleet := names collect: [ :each | self stayingKeeperOf: each ].
	authority issuer period: TesseraProfile credentialRotationMicros bound: 4.
	keys := fleet collect: [ :each | each trust credential publicKey ].
	names do: [ :each | self order: each ].
	self stepUntil: [ self rotations = 5 and: [ fleet allSatisfy: [ :each | each isStaying and: [ each trust credential epoch = authority epoch and: [ each store isRotating not ] ] ] ] ].
	self rounds: 5.
	1 to: 5 do: [ :each |
		self assertOneKey: (fleet at: each) of: (names at: each).
		self deny: (fleet at: each) trust credential publicKey = (keys at: each) ].
	floors := (authority journal records select: [ :each | each first = 95 ]) collect: [ :each | TesseraFloor fromSigned: (each at: 7) ].
	self assert: (floors allSatisfy: [ :each | each revoked size <= 4 ]).
	self assert: authority epoch > 1.
	self assert: authority issuer floor epoch > 1.
	early := (authority journal records select: [ :each | each first = 99 and: [ each at: 4 ] ]) size.
	self assert: early equals: authority epoch - 1.
	Transcript show: 'a rotation of the fleet, 5 machines where a floor lists 4: at most ' , (floors inject: 0 into: [ :most :each | most max: each revoked size ]) printString , ' revocations on the list, ' , early printString , ' epochs advanced early'; cr
]

{ #category : #helpers }
TesseraKeyRotationTest >> authorityOver: aStore journal: aJournal [
	"The identity authority on a machine whose trust store a test stops, begun where it is new."
	| made suite |
	suite := self suite.
	made := TesseraIssuingAuthority store: aStore machines: TesseraTestDeployment voters lease: 4000000 journal: aJournal.
	made isBegun ifFalse: [
		made beginWith: (suite
			signRecord: (TesseraTrustRecords issuerSuite: suite suiteNumber deployment: 'shop' utf8Encoded lineage: 1 publicKey: (suite publicKeyOf: TesseraTrustSuite issuerKeyName))
			key: 'root') ].
	made obeying: #('ops').
	^ made
]

{ #category : #tests }
TesseraKeyRotationTest >> testTheAuthorityRotatesItsOwnKey [
	"§6.5.3, after 'Key rotation' 7: the machine that holds the issuer's key rotates its own there, on an order and by the same transition. Its channels end by the floor and are opened again under the new credential. A lease and a session that it signed before are refused, and stated anew (§6.4.3, 'A lease whose signer is refused'; §6.5.5, 'Re-attestation'), and nobody is given a statement that it had kept from under its old key (TesseraAuthority signedOnce:about:body:do:)."
	| first before holder request session statement grant ended kept earlier |
	first := self stayingKeeperOf: 'node-4'.
	before := authority credential.
	statement := TesseraStatement fromSigned: (authority issueSessionTo: 'bob' utf8Encoded).
	session := statement body first.
	ended := (TesseraStatement fromSigned: (authority issueSessionTo: 'eve' utf8Encoded)) body first.
	holder := TesseraLeaseHolder machine: 'node-1' utf8Encoded group: 1 servingEpoch: 1 suite: self suite credential: authority credentialBytes floor: authority floorBytes bootNonce: 7.
	request := holder requestDue.
	authority closeExpiredAt: loop reading.
	authority requestLease: request at: loop reading.
	grant := (authority commitGrants: (authority proposeGrantsAt: loop reading) at: loop reading) first at: 3.
	self assert: (holder take: grant).
	kept := [ { authority attestSession: session for: 'bob' utf8Encoded. authority closeSession: ended requestedBy: 'eve' utf8Encoded. authority requestLease: request at: loop reading } ].
	earlier := kept value.
	self assert: kept value = earlier.
	self order: 'authority'.
	authority turn.
	"Asked at once: the loop takes a turn of its own each second."
	self assert: authority keyWords notNil.
	self assert: self rotations equals: 1.
	self deny: authority credential publicKey = before publicKey.
	self assert: authority keyName equals: 'authority.2'.
	self assert: (authority issuer floor refuses: before).
	self assert: (authority issuer enrollmentOf: 'authority' utf8Encoded) certifiedKey = authority credential publicKey.
	self assert: (authority issuer ordersOf: 'authority' utf8Encoded) isEmpty.
	self stepUntil: [ first trust floor refuses: before ].
	self stepUntil: [ first isStaying ].
	self assert: (first trust authorities collect: [ :each | each identity ]) asArray equals: { authority credential identity }.
	self deny: (holder floor: authority floorBytes credentials: { authority credentialBytes }).
	self deny: holder isLive.
	self deny: holder requestDue = request.
	{ statement signed } , earlier do: [ :each |
		self should: [ (TesseraStatement fromSigned: each) verifiedWith: self suite signer: before floor: authority issuer floor roleKind: 2 ] raise: TesseraTrustRefused ].
	kept value do: [ :each |
		(TesseraStatement fromSigned: each) verifiedWith: self suite signer: authority credential floor: authority issuer floor roleKind: 2 ].
	authority turn; turn.
	self assert: authority keyWords isNil.
	self assert: self rotations equals: 1
]

{ #category : #tests }
TesseraKeyRotationTest >> testAStopWhileTheAuthorityRotatesItsOwnKey [
	"§7.10, 'A crash in the transition', on the machine that holds the issuer's key: its process stops before each record of its trust store, and between the pair's and the transition. The next start goes on with the same pair, one transition is made, and what the machine shows is what its record holds."
	0 to: 4 do: [ :point | | name memory disk store trustJournal made order again |
		name := 'authority'.
		memory := TesseraMemoryStore node: 0 quota: 4000000.
		disk := TesseraMemoryDisk empty.
		trustJournal := TesseraTrustJournalProbe on: memory incarnation: 1.
		store := TesseraTrustStore on: trustJournal suite: self suite.
		self provision: store as: name number: 1.
		made := self authorityOver: store journal: (TesseraAuthorityMain journalOn: disk).
		order := made issuer order: name utf8Encoded caller: 'ops' utf8Encoded key: #[1].
		point = 4
			ifTrue: [ store beginRotation: order ]
			ifFalse: [
				trustJournal limit: trustJournal size + point.
				[ made turn ] on: TesseraAuthorityUnavailable do: [ :e | e return: nil ] ].
		self assert: ((made issuer ordersOf: name utf8Encoded) isEmpty = (point = 1 or: [ point = 2 or: [ point = 3 ] ])) description: point printString.
		made crash.
		trustJournal detach.
		again := self
			authorityOver: (TesseraTrustStore on: (TesseraTrustJournal on: memory incarnation: 2) suite: self suite)
			journal: (TesseraAuthorityMain journalOn: disk).
		again turn.
		self assert: (again journal records select: [ :each | each first = 95 ]) size equals: 1.
		self assert: again keyName equals: 'authority.2'.
		self assert: (again issuer enrollmentOf: name utf8Encoded) certifiedKey = again credential publicKey.
		self assert: again trust floor signed equals: again issuer floor signed.
		self assert: (again trust stands: again credential).
		self assert: (again issuer standingOf: name utf8Encoded) size equals: 1.
		again crash ]
]

{ #category : #tests }
TesseraKeyRotationTest >> testRisesThatWaitTogether [
	"§6.5.3, 'The size of a floor statement', where the list is full: a rotation and an operator's revocation wait together, for a machine that does not come back in time. The rotation raises the floor to the second epoch and fills the list again. The revocation, and a second rotation that is ordered now, need the third: both are prepared again and give the machines in reach their time again, though the time that each had at the second epoch is over. So the machine that is on its way to the third epoch never enrolls. Nor does the one whose time was over: its credential at the second epoch was sent to it, and waits on its channel."
	| first other third operator spare |
	first := self stayingKeeperOf: 'node-4'.
	other := self stayingKeeperOf: 'node-5'.
	third := self stayingKeeperOf: 'node-6'.
	self away: third.
	self revokeSpares: 1.
	self stepUntil: [ { first. other } allSatisfy: [ :each | each isStaying and: [ each trust credential epoch = 2 ] ] ].
	operator := self callerNamed: 'ops'.
	spare := (TesseraCredential fromSigned: ((authority admit: 'spare' utf8Encoded over: (self suite publicKeyOf: 'spare') roles: { self voter }) at: 3)) identity.
	self revokeSpares: 1.
	self assert: { authority epoch. authority issuer floor epoch. authority issuer floor revoked size } equals: #(2 1 2) asArray.
	loop waitForMachines: 0.
	loop holdsRiseFor: 'node-4' utf8Encoded.
	loop waitForMachines: 60000000.
	operator write: (TesseraAuthorityWire actRequest: #revoke argument: spare key: spare).
	self stepUntil: [ (authority issuer enrollmentOf: 'spare' utf8Encoded) isEnabled not ].
	loop waitForMachines: 600000000.
	self order: 'node-4'.
	self stepUntil: [ self rotations = 1 ].
	self away: other.
	self assert: { authority epoch. authority issuer floor epoch. authority issuer floor revoked size } equals: #(3 2 2) asArray.
	self stepUntil: [ first store isRotating not and: [ first isStaying ] ].
	self order: 'node-4'.
	loop letPass: 60000000.
	self rounds: 20.
	self assert: first store isRotating.
	self assert: self rotations equals: 1.
	self assert: (authority issuer machineOfCredential: spare) notNil.
	self assert: authority issuer floor epoch equals: 2.
	self back: other; back: third.
	self stepUntil: [ self rotations = 2 and: [ (authority issuer machineOfCredential: spare) isNil ] ].
	self untilOneKey: first of: 'node-4'.
	self stepUntil: [ { other. third } allSatisfy: [ :each | each isStaying and: [ each trust credential epoch = authority epoch ] ] ].
	self assertOneKey: other of: 'node-5'.
	self assertOneKey: third of: 'node-6'.
	self assert: authority issuer floor revoked size <= 2
]

{ #category : #tests }
TesseraKeyRotationTest >> testAHandOverPassedOverIsNotTaken [
	"§6.5.3, 'Key rotation' 6: the callers' Task met a floor that refuses the credential which the loop handed it, and passes that one over; it still shows the one before, so that the old pair stays until it has taken the next."
	| keeper shared theirs old |
	keeper := self stayingKeeperOf: 'node-4'.
	shared := TesseraSharedTrust of: keeper trust.
	theirs := TesseraSharedTrust task: shared ends suite: keeper trust suite.
	keeper destroyWhen: [ shared isTaken ].
	old := keeper trust keyName.
	self order: 'node-4'.
	self stepUntil: [ keeper isStaying and: [ self rotations = 1 and: [ keeper store isRotating not ] ] ].
	shared step.
	self away: keeper.
	self turnEpoch; turnEpoch.
	keeper trust meetFloor: authority floorBytes issuer: keeper trust issuer.
	theirs first recorder: nil.
	theirs first meetFloor: authority floorBytes issuer: keeper trust issuer.
	(theirs at: 2) value.
	self assert: theirs first keyName equals: old.
	self deny: shared isTaken.
	keeper step.
	self assert: ((rings at: 'node-4') includes: old).
	self back: keeper.
	self stepUntil: [ keeper isStaying and: [ keeper trust credential epoch = authority epoch ] ].
	shared step.
	self deny: shared isTaken.
	(theirs at: 2) value.
	self assert: shared isTaken.
	self rounds: 2.
	self assert: (rings at: 'node-4') asArray equals: { theirs first keyName }.
	self deny: theirs first keyName = old
]

{ #category : #tests }
TesseraKeyRotationTest >> testADirectoryOfKeysThatFails [
	"A machine that can make no pair asks for nothing, says why once, and goes on: a node with its credential, the authority with its process, though the order names its own machine. Once the directory works again the order is carried out; an old pair that cannot be destroyed is told of, and tried again at the next start."
	| var keeper authoritysRing trustStore made order |
	keeper := self stayingKeeperOf: 'node-4'.
	(rings at: 'node-4') add: #broken.
	self order: 'node-4'.
	self rounds: 50.
	self assert: lines asArray equals: #('this machine''s key is not changed yet: the directory of keys fails') asArray.
	self assert: keeper isStaying.
	(rings at: 'node-4') remove: #broken.
	keeper destroyWhen: [ (rings at: 'node-4') add: #broken. true ].
	self stepUntil: [ keeper isStaying and: [ self rotations = 1 and: [ keeper store hasRetiredKeys not and: [ keeper store isRotating not ] ] ] ].
	self assert: lines last equals: 'the replaced key pair node-4 is not destroyed: the directory of keys fails'.
	(rings at: 'node-4') remove: #broken.
	self assert: (rings at: 'node-4') size equals: 2.
	keeper := self startAgain: keeper of: 'node-4'.
	self untilOneKey: keeper of: 'node-4'.
	authoritysRing := Set new.
	trustStore := TesseraTrustStore
		on: (TesseraTrustJournal on: (TesseraMemoryStore node: 0 quota: 4000000) incarnation: 1)
		suite: (TesseraKeyRingSuite over: authoritysRing).
	self provision: trustStore as: 'authority' number: 1.
	authoritysRing add: 'root'; add: TesseraTrustSuite issuerKeyName.
	made := self authorityOver: trustStore journal: (TesseraAuthorityMain journalOn: TesseraMemoryDisk empty).
	order := made issuer order: 'authority' utf8Encoded caller: 'ops' utf8Encoded key: #[1].
	authoritysRing add: #broken.
	made turn; turn.
	self assert: made keyWords equals: 'this machine''s key is not changed yet: the directory of keys fails'.
	self assert: (made issuer ordersOf: 'authority' utf8Encoded) asArray equals: { order }.
	authoritysRing remove: #broken.
	made turn.
	self assert: made keyWords equals: 'this machine''s key was changed on the order ' , (TesseraTce hexOf: order).
	self assert: (authoritysRing includes: 'authority.2').
	self deny: (authoritysRing includes: 'authority').
	made crash
]
