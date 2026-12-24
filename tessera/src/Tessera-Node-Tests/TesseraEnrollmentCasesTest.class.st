"Cases of TESSERA §7.10 that need the issuer, a machine, a second party and a peer in one run (§6.5.3; TM7's slice 7z), over the deployment of TesseraKeyRotationTest, node-4 being the peer that takes channels (TesseraForcedRiseTest listenAs:).

The cases: a machine departs in good order, and no floor statement ever lists it, or it is provisioned again, once its credential is revoked; an excluded machine is refused whatever it asks and whenever, until it is provisioned again; a second party with a copy of the secret asks before the machine does, which is the residual risk of §6.5.3: it holds the identity until an operator excludes the machine and provisions it again; a key and its secret in two hands, where the voter asked first and where it asked last; a key pair lost and its secret kept; an opening that a machine cannot sign; a suspected key, whose holder a peer refuses once it has the floor of the rotation; and nobody but an authorized caller revokes a credential or orders a rotation, or names either by anything but its identity, and the record of an act outlives a restart of the authority. The runs print the acts of an operator that they took, and that of the suspected key its times."
Class {
	#name : #TesseraEnrollmentCasesTest,
	#superclass : #TesseraForcedRiseTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraEnrollmentCasesTest class >> testSelectors [
	"My own cases alone, not those of my superclass."
	^ #(#testADepartureInGoodOrder #testADepartedMachineIsProvisionedAgain #testAnExcludedMachineIsRefused #testASecretTakenBeforeTheFirstEnrollment #testADisclosedSecretWhereTheVoterAskedFirst #testADisclosedSecretWhereTheVoterAskedLast #testNobodyElseRevokesOrOrders #testAnActIsOnRecordAfterARestart #testALostKeyPair #testAnOpeningThatNobodyCanSign #testASuspectedKeyAtAPeer)
]

{ #category : #helpers }
TesseraEnrollmentCasesTest >> connectionsUnder: aTrust [
	"The connections of a party that shows what aTrust does, stepped with the others."
	| made |
	made := TesseraConnections trust: aTrust.
	all add: made.
	^ made
]

{ #category : #helpers }
TesseraEnrollmentCasesTest >> floorsOnRecord [
	"Every floor statement that the authority has on record, signed or begun with, in its order."
	| place |
	place := Dictionary new.
	place at: 91 put: 4; at: 95 put: 7; at: 96 put: 6; at: 100 put: 2.
	^ (authority journal records select: [ :each | place includesKey: each first ]) collect: [ :each | TesseraFloor fromSigned: (each at: (place at: each first)) ]
]

{ #category : #helpers }
TesseraEnrollmentCasesTest >> credentialsOnRecordOf: aName [
	"The identities of the credentials that the issuer ever recorded for the machine."
	^ (authority journal records select: [ :each | each first = 94 and: [ (each at: 2) = aName utf8Encoded ] ]) collect: [ :each | (TesseraCredential fromSigned: (each at: 4)) identity ]
]

{ #category : #helpers }
TesseraEnrollmentCasesTest >> stranger: aRing as: aName [
	"What a second party holds that was provisioned with the root key and a name, and has the key pairs of aRing and no credential."
	^ TesseraMachineTrust
		suite: (TesseraKeyRingSuite over: aRing)
		rootKey: (self suite publicKeyOf: 'root')
		deployment: 'shop' utf8Encoded
		lineage: 1
		machine: aName utf8Encoded
]

{ #category : #helpers }
TesseraEnrollmentCasesTest >> isRenewed: aTrust [
	"Whether the issuer renews the credential of aTrust, on a channel opened for it; the renewal is installed."
	| link answer |
	link := self openingOf: aTrust.
	link isOpen ifFalse: [ ^ false ].
	answer := self renewOn: link.
	link close.
	answer first = #renewed ifFalse: [ ^ false ].
	aTrust takeRenewal: (answer at: 2).
	^ true
]

{ #category : #helpers }
TesseraEnrollmentCasesTest >> isRefusedOnceMore: aKeeper [
	"aKeeper's machine asks to enroll now; whether it is refused, and has no credential and no channel."
	| count |
	count := aKeeper instVarNamed: 'attempts'.
	aKeeper renewSoon.
	self stepUntil: [ (aKeeper instVarNamed: 'attempts') > count and: [ (aKeeper instVarNamed: 'link') isNil ] ].
	^ aKeeper store isCertified not and: [ aKeeper isStaying not and: [ aKeeper connections openCount = 0 ] ]
]

{ #category : #helpers }
TesseraEnrollmentCasesTest >> isBack: aKeeper as: aName [
	"Wait until the machine stays on its channel under a credential that stands; whether it is over the key that the record holds, under the second provisioning number."
	| record |
	self stepUntil: [ aKeeper isStaying and: [ aKeeper store isCertified and: [ (authority issuer floor refuses: aKeeper trust credential) not ] ] ].
	record := authority issuer enrollmentOf: aName utf8Encoded.
	^ record provisioning = 2 and: [ record certifiedKey = aKeeper trust credential publicKey ]
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testADepartureInGoodOrder [
	"§7.10: the record of node-5 is disabled and nothing revoked. The machine goes on until the floor passes it and is told of no renewal; no floor statement lists its credential, among them one that lists another's; once the floor has passed the credential, a copy of the machine's keys opens no channel, to the issuer or to a peer, and is not certified."
	| peerKeeper leaving copy listed |
	peerKeeper := self stayingKeeperOf: 'node-4'.
	leaving := self stayingKeeperOf: 'node-5'.
	self listenAs: peerKeeper.
	copy := self copyOf: leaving named: 'node-5'.
	(self callerNamed: 'ops') close.
	authority exclude: 'node-5' utf8Encoded caller: 'ops' utf8Encoded.
	self assert: (self peerTakes: (self connectionsUnder: copy)).
	self deny: (self isRenewed: copy).
	self revokeSpares: 1.
	authority issuer period: TesseraProfile credentialRotationMicros bound: 4.
	self stepUntil: [ peerKeeper isStaying and: [ peerKeeper trust credential epoch = authority epoch ] ].
	self turnEpoch; turnEpoch; turnEpoch.
	self stepUntil: [ peerKeeper isStaying and: [ peerKeeper trust floor signed = authority issuer floor signed ] ].
	self away: leaving.
	self assert: (self credentialsOnRecordOf: 'node-5') size equals: 1.
	listed := self floorsOnRecord inject: #() into: [ :sum :each | sum , each revoked asArray ].
	self assert: listed notEmpty.
	self deny: (listed includes: copy credential identity).
	self assert: (authority issuer floor refuses: copy credential).
	self deny: (self openingOf: copy) isOpen.
	refusals := OrderedCollection new.
	self deny: (self peerTakes: (self connectionsUnder: copy)).
	self assert: (refusals last includesSubstring: 'the floor refuses').
	self deny: (self as: copy secret: 'node-5.p1' ask: [ :asking | asking toEnroll: copy keyName ]).
	self assert: (self standingOf: 'node-5') equals: 0
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testASecretTakenBeforeTheFirstEnrollment [
	"§7.10. A failure of safety outside the fault model (§6.5.1): the peer takes the second party for the voter of its group, until an operator acts."
	| peerKeeper ring thief theirs machine acts |
	peerKeeper := self stayingKeeperOf: 'node-4'.
	self listenAs: peerKeeper.
	self expect: 'node-5'.
	machine := self keeperOf: (self storeOf: 'node-5' number: 1).
	machine staying: true.
	ring := Set new.
	ring add: 'theirs'.
	thief := self stranger: ring as: 'node-5'.
	self assert: (self as: thief secret: 'node-5.p1' ask: [ :asking | asking toEnroll: 'theirs' ]).
	self assert: authority contestedMachines isEmpty.
	theirs := self connectionsUnder: thief.
	self assert: (self peerTakes: theirs).

	"The machine asks throughout, and the second party renews through two periods."
	keepers add: machine.
	self assert: (self isRefusedOnceMore: machine).
	self assert: authority contestedMachines asArray equals: { 'node-5' utf8Encoded }.
	self assert: lines size equals: 2.
	self assert: lines first equals: 'the machine node-5 is contested: a holder of its enrollment secret asked for a key that its record refuses'.
	self assert: (lines last includesSubstring: 'no credential was issued to this machine').
	2 to: 3 do: [ :epoch |
		self turnEpoch.
		self assert: (self isRefusedOnceMore: machine).
		self assert: (self isRenewed: thief).
		self assert: thief credential epoch equals: epoch.
		self assert: (self peerTakes: theirs) ].
	self assert: (authority journal records select: [ :each | each first = 101 ]) size equals: 1.
	self assert: (self issued: 2 to: 'node-5') equals: 2.

	"An operator revokes what stands, which excludes the machine, and provisions it again."
	self callerNamed: 'ops'.
	acts := self actsOfAnOperator.
	[ (authority issuer standingOf: 'node-5' utf8Encoded) isEmpty ] whileFalse: [ | identity |
		identity := (authority issuer standingOf: 'node-5' utf8Encoded) first first.
		authority revoke: identity caller: 'ops' utf8Encoded key: identity ].
	self stepUntil: [ peerKeeper trust floor signed = authority issuer floor signed ].
	self deny: (self isRenewed: thief).
	refusals := OrderedCollection new.
	self deny: (self peerTakes: theirs).
	self assert: (refusals last includesSubstring: 'the floor refuses').
	self assert: (self expect: 'node-5') equals: 2.
	self deny: (self as: thief secret: 'node-5.p1' ask: [ :asking | asking toEnroll: 'theirs' ]).
	self assert: (self isRefusedOnceMore: machine).
	self provision: machine store as: 'node-5' number: 2.
	machine renewSoon.
	self assert: (self isBack: machine as: 'node-5').
	self assert: (self peerTakes: machine connections).
	self assert: (self standingOf: 'node-5') equals: 1.
	self assert: authority contestedMachines isEmpty.
	Transcript show: 'a secret taken before the first enrollment: the second party was granted, renewed twice and taken for a voter; the recovery took ' , (self actsOfAnOperator - acts) printString , ' records of an operator''s acts, the mark was told by a line of the authority''s process'; cr
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testADisclosedSecretWhereTheVoterAskedFirst [
	"§7.10, 'A key and its secret together', the second run: the second party is refused and marks the record, on the rotation and over the old key. The voter stays counted, enrolling over its key where it asks, until it is excluded; then it is provisioned again, and the disclosed secret is worth nothing."
	| peerKeeper voter thief order var acts identity |
	peerKeeper := self stayingKeeperOf: 'node-4'.
	voter := self stayingKeeperOf: 'node-5'.
	self listenAs: peerKeeper.
	thief := self copyOf: voter named: 'node-5'.
	acts := self actsOfAnOperator.
	order := self order: 'node-5'.
	self untilOneKey: voter of: 'node-5'.
	{ [ :asking | asking toRotateFrom: thief keyName to: 'theirs' order: order ]. [ :asking | asking toEnroll: thief keyName ] } do: [ :each |
		self deny: (self as: thief secret: 'node-5.p1' ask: each).
		self assert: authority contestedMachines asArray equals: { 'node-5' utf8Encoded }.
		self assert: voter isStaying.
		self assert: (self peerTakes: voter connections).
		authority issuer clearMarkOf: 'node-5' utf8Encoded ].
	acts := acts + 2.
	self assert: (self as: voter trust secret: 'node-5.p1' ask: [ :asking | asking toEnroll: voter trust keyName ]).
	identity := voter trust credential identity.
	self callerNamed: 'ops'.
	acts := acts + 1.
	authority revoke: identity caller: 'ops' utf8Encoded key: identity.
	self stepUntil: [ peerKeeper trust floor signed = authority issuer floor signed ].
	self deny: (self peerTakes: voter connections).
	self assert: (self expect: 'node-5') equals: 2.
	self deny: (self as: thief secret: 'node-5.p1' ask: [ :asking | asking toEnroll: 'theirs' ]).
	self provision: voter store as: 'node-5' number: 2.
	voter renewSoon.
	self assert: (self isBack: voter as: 'node-5').
	self assert: (self peerTakes: voter connections).
	self assert: self rotations equals: 1.
	Transcript show: 'a key and its secret together, the voter first: ' , (self actsOfAnOperator - acts) printString , ' records of an operator''s acts, the order among them'; cr
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testADisclosedSecretWhereTheVoterAskedLast [
	"The first run: the second party is granted, outside the fault model. The voter's enrollment is refused over the key that it had and over the one that it made, and marks the record, until an operator acts."
	| peerKeeper voter thief order var acts identity |
	peerKeeper := self stayingKeeperOf: 'node-4'.
	voter := self stayingKeeperOf: 'node-5'.
	self listenAs: peerKeeper.
	thief := self copyOf: voter named: 'node-5'.
	self away: voter.
	acts := self actsOfAnOperator.
	order := self order: 'node-5'.
	self assert: (self as: thief secret: 'node-5.p1' ask: [ :asking | asking toRotateFrom: thief keyName to: 'theirs' order: order ]).
	self assert: (self peerTakes: (self connectionsUnder: thief)).
	(rings at: 'node-5') add: 'made'.
	{ voter trust keyName. 'made' } do: [ :each |
		self assert: authority contestedMachines isEmpty.
		self deny: (self as: voter trust secret: 'node-5.p1' ask: [ :asking | asking toEnroll: each ]).
		self assert: authority contestedMachines asArray equals: { 'node-5' utf8Encoded }.
		authority issuer clearMarkOf: 'node-5' utf8Encoded ].
	acts := acts + 2.
	(rings at: 'node-5') remove: 'made'.
	identity := (authority issuer standingOf: 'node-5' utf8Encoded) first first.
	self callerNamed: 'ops'.
	acts := acts + 1.
	authority revoke: identity caller: 'ops' utf8Encoded key: identity.
	self assert: (self expect: 'node-5') equals: 2.
	self provision: voter store as: 'node-5' number: 2.
	self back: voter.
	voter renewSoon.
	self assert: (self isBack: voter as: 'node-5').
	self assert: (self peerTakes: voter connections).
	self deny: (self openingOf: thief) isOpen.
	Transcript show: 'a key and its secret together, the voter last: ' , (self actsOfAnOperator - acts) printString , ' records of an operator''s acts, the order among them'; cr
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testNobodyElseRevokesOrOrders [
	"§7.10, 'Revocation is an act of §6.3' and 'No order, no rotation': over three rotation periods the authority's loop, its timer and the machines that stay place no order and revoke nothing. A caller that was not authorized, a voter, and the issuer's own machine as a caller are refused; so is an authorized request that names the credential or the machine by anything but its identity."
	| keeper voter operator stranger its names count refused |
	keeper := self stayingKeeperOf: 'node-4'.
	voter := self stayingKeeperOf: 'node-5'.
	count := [ (authority journal records select: [ :each | #(93 95 96 97 98) includes: each first ]) size ].
	2 to: 4 do: [ :epoch |
		self turnEpoch.
		authority turn.
		self stepUntil: [ { keeper. voter } allSatisfy: [ :each | each isStaying and: [ each trust credential epoch = epoch ] ] ] ].
	operator := self callerNamed: 'ops'.
	stranger := self callerNamed: 'eve'.
	its := keeper trust credential.
	refused := [ :link :act :argument |
		self assert: (self act: act argument: argument key: #[1] on: link) first equals: #refused ].
	{ stranger. self channelOf: voter store } do: [ :link |
		refused value: link value: #revoke value: its identity.
		refused value: link value: #order value: 'node-4' utf8Encoded.
		refused value: link value: #exclude value: 'node-4' utf8Encoded ].
	#('authority' 'issuer' 'timer' '') do: [ :each |
		self should: [ authority revoke: its identity caller: each utf8Encoded key: #[1] ] raise: TesseraAuthorityRefused.
		self should: [ authority order: 'node-4' utf8Encoded caller: each utf8Encoded key: #[1] ] raise: TesseraAuthorityRefused ].
	names := { its signed. its publicKey. 'node-4.1' utf8Encoded. 'NODE-4' utf8Encoded. #[] }.
	names , { 'node-4' utf8Encoded } do: [ :each | refused value: operator value: #revoke value: each ].
	names , { its identity } do: [ :each | refused value: operator value: #order value: each ].
	self assert: count value equals: 0.
	self assert: (self floorsOnRecord allSatisfy: [ :each | each revoked asArray isEmpty ]).
	self assert: (self act: #revoke argument: its identity key: #[1] on: operator) first equals: #account.
	self assert: (self act: #order argument: 'node-5' utf8Encoded key: #[2] on: operator) first equals: #account.
	self assert: count value equals: 2
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testAnActIsOnRecordAfterARestart [
	"§7.10, 'Revocation is an act of §6.3': the reply to an authorized request is lost, the authority starts again, and the caller retries under the same key. The credential is revoked once, and the record names the caller and the key."
	| keeper var operator its records before |
	keeper := self stayingKeeperOf: 'node-4'.
	its := keeper trust credential.
	self away: keeper.
	operator := self callerNamed: 'ops'.
	operator write: (TesseraAuthorityWire actRequest: #revoke argument: its identity key: #[1 2]).
	self stepUntil: [ (authority issuer floor refuses: its) ].
	operator close.
	before := authority issuer floor signed.
	loop crash; restart.
	self assert: authority issuer floor signed equals: before.
	operator := self channelOf: (self renewedStoreOf: 'ops').
	self assert: (self act: #revoke argument: its identity key: #[1 2] on: operator) first equals: #account.
	self assert: authority issuer floor signed equals: before.
	self assert: authority issuer floor revoked asArray equals: { its identity }.
	records := authority journal records select: [ :each | each first = 96 ].
	self assert: records size equals: 1.
	self assert: (records first copyFrom: 2 to: 5) asArray = { 'node-4' utf8Encoded. its identity. 'ops' utf8Encoded. #[1 2] }.
	self assert: (self act: #revoke argument: authority credential identity key: #[1 2] on: operator) first equals: #refused
]

{ #category : #helpers }
TesseraEnrollmentCasesTest >> renewedStoreOf: aName [
	"The caller's machine, which enrolls again under the secret that it has."
	| store |
	(journals at: aName) detach.
	store := self storeOf: aName number: 1.
	self assert: (self ask: store) isDone.
	^ store
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testALostKeyPair [
	"§7.10: the machine's pair is gone while its credential stands, and it has its secret. Its requests over a new key are refused and mark the record, while the credential stands and once the floor has passed it. An operator excludes the machine and provisions it again: two acts. The old credential still stands at the floor that the machine holds: its keeper tries a channel under it first, which ends since nobody can sign for it, and enrolls then."
	| keeper acts lost old |
	keeper := self stayingKeeperOf: 'node-5'.
	self away: keeper.
	lost := keeper trust keyName.
	old := keeper trust credential publicKey.
	(rings at: 'node-5') remove: lost; add: 'made'.
	#(1 3) do: [ :epoch |
		self assert: authority epoch equals: epoch.
		self deny: (self as: keeper trust secret: 'node-5.p1' ask: [ :asking | asking toEnroll: 'made' ]).
		self assert: authority contestedMachines asArray equals: { 'node-5' utf8Encoded }.
		epoch = 1 ifTrue: [ self turnEpoch; turnEpoch ] ].
	self assert: (self standingOf: 'node-5') equals: 0.
	(rings at: 'node-5') remove: 'made'.
	acts := self actsOfAnOperator.
	authority exclude: 'node-5' utf8Encoded caller: 'ops' utf8Encoded.
	self assert: (self expect: 'node-5') equals: 2.
	self provision: keeper store as: 'node-5' number: 2.
	self back: keeper.
	keeper renewSoon.
	self assert: (self isBack: keeper as: 'node-5').
	self deny: keeper trust credential publicKey = old.
	Transcript show: 'a lost key pair: ' , (self actsOfAnOperator - acts) printString , ' acts of an operator, the exclusion and the provisioning'; cr
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testAnOpeningThatNobodyCanSign [
	"A machine whose own key pair is out of reach, as where its directory of keys fails for a while, answers no opening: that connection ends alone, with a word for the operator, and the machine's loop goes on. Once the pair is there again it takes the next."
	| peerKeeper voter pair ring |
	peerKeeper := self stayingKeeperOf: 'node-4'.
	voter := self stayingKeeperOf: 'node-5'.
	self listenAs: peerKeeper.
	self assert: (self peerTakes: voter connections).
	ring := rings at: 'node-4'.
	pair := peerKeeper trust keyName.
	ring remove: pair.
	self deny: (self peerTakes: voter connections).
	self assert: refusals last equals: 'TesseraTrustUnavailable: no key pair named ' , pair.
	ring add: pair.
	self assert: (self peerTakes: voter connections)
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testASuspectedKeyAtAPeer [
	"§7.10, 'A suspected key, in band' and 'A rotation', their reports: a second party holds a copy of the voter's key and a channel to a peer. On the order the voter rotates; the peer closes that channel once it has the new floor, and opens no other. The times are those of one process over loopback."
	| peerKeeper other voter thief theirs link old began transition last acts |
	peerKeeper := self stayingKeeperOf: 'node-4'.
	voter := self stayingKeeperOf: 'node-5'.
	other := self stayingKeeperOf: 'node-6'.
	self listenAs: peerKeeper.
	old := voter trust credential.
	thief := self copyOf: voter named: 'node-5'.
	theirs := self connectionsUnder: thief.
	link := self linkToPeerOver: theirs.
	self stepUntil: [ link isOpen ].
	acts := self actsOfAnOperator.
	began := SystemClock monotonicMillis.
	self order: 'node-5'.
	self stepUntil: [ self rotations = 1 ].
	transition := SystemClock monotonicMillis - began.
	self stepUntil: [ { peerKeeper. other } allSatisfy: [ :each | each trust floor refuses: old ] ].
	last := SystemClock monotonicMillis - began.
	self stepUntil: [ link isClosed or: [ (link tesseraPull: 1) = #closed ] ].
	self deny: (self peerTakes: theirs).
	self untilOneKey: voter of: 'node-5'.
	self assert: (self peerTakes: voter connections).
	self assert: self actsOfAnOperator - acts equals: 1.
	Transcript show: 'a suspected key: ' , transition printString , ' ms from the order to the transition, ' , last printString , ' ms to the last peer''s floor; no act of an operator but the order'; cr
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testADepartedMachineIsProvisionedAgain [
	"§7.10, 'A departure in good order', its second half: while the credential of the disabled record stands the issuer does not provision the machine, since its new key would be refused beside it. Once the credential is revoked it does, and the machine enrolls at once over a new key, before the floor has risen, with no mark."
	| peerKeeper leaving old count |
	peerKeeper := self stayingKeeperOf: 'node-4'.
	leaving := self stayingKeeperOf: 'node-5'.
	self listenAs: peerKeeper.
	old := leaving trust credential.
	(self callerNamed: 'ops') close.
	authority exclude: 'node-5' utf8Encoded caller: 'ops' utf8Encoded.
	self away: leaving.
	(rings at: 'node-5') remove: leaving trust keyName.
	count := (authority journal records select: [ :each | each first = 92 ]) size.
	self should: [ self expect: 'node-5' ] raise: TesseraAuthorityRefused.
	self turnEpoch.
	self should: [ self expect: 'node-5' ] raise: TesseraAuthorityRefused.
	self assert: (authority journal records select: [ :each | each first = 92 ]) size equals: count.
	authority revoke: old identity caller: 'ops' utf8Encoded key: old identity.
	self assert: (self expect: 'node-5') equals: 2.
	self provision: leaving store as: 'node-5' number: 2.
	self back: leaving.
	leaving renewSoon.
	self assert: (self isBack: leaving as: 'node-5').
	self assert: authority issuer floor epoch equals: old epoch.
	self deny: leaving trust credential publicKey = old publicKey.
	self assert: (self peerTakes: leaving connections).
	self assert: (authority journal records noneSatisfy: [ :each | each first = 101 ])
]

{ #category : #tests }
TesseraEnrollmentCasesTest >> testAnExcludedMachineIsRefused [
	"§7.10, 'Exclusion': node-5 holds credentials of two epochs, and that of the first is revoked. The record is disabled in the very record of the journal that has the floor listing it. From then on a renewal under the other credential, which stands, and an enrollment on the secret are refused: at once, after the authority started again, and after a forced rise that dropped the credential from the list. It is not provisioned again while the other stands. Then it is: the old secret is refused, and the new one enrolls it over a new key."
	| machine var copy first record asks |
	machine := self stayingKeeperOf: 'node-5'.
	first := machine trust credential.
	self turnEpoch.
	self stepUntil: [ machine isStaying and: [ machine trust credential epoch = 2 ] ].
	self away: machine.
	copy := self copyOf: machine named: 'node-5'.
	(self callerNamed: 'ops') close.
	authority revoke: first identity caller: 'ops' utf8Encoded key: first identity.
	record := authority journal records detect: [ :each | each first = 96 ].
	self assert: ((TesseraFloor fromSigned: (record at: 6)) revoked includes: first identity).
	self assert: (self floorsOnRecord detect: [ :each | each revoked includes: first identity ]) signed equals: (record at: 6).
	self deny: (authority issuer enrollmentOf: 'node-5' utf8Encoded) isEnabled.
	asks := [ :opens | | link |
		link := self openingOf: copy.
		self assert: link isOpen equals: opens.
		link close.
		self deny: (self isRenewed: copy).
		self deny: (self as: copy secret: 'node-5.p1' ask: [ :asking | asking toEnroll: copy keyName ]).
		self deny: (self as: copy secret: 'node-5.p1' ask: [ :asking | asking toEnroll: 'theirs' ]).
		self assert: (self credentialsOnRecordOf: 'node-5') size equals: 2 ].
	asks value: true.
	self should: [ self expect: 'node-5' ] raise: TesseraAuthorityRefused.
	loop crash; restart.
	loop enrollingWith: TesseraTrustSuite masterSecretName announcing: [ :line | lines add: line ].
	asks value: true.
	[ authority issuer floor epoch > 2 ] whileFalse: [ self revokeSpares: 1 ].
	self deny: (authority issuer floor revoked includes: first identity).
	asks value: false.
	self assert: (self expect: 'node-5') equals: 2.
	asks value: false.
	self deny: (self as: copy number: 2 secret: 'node-5.p1' ask: [ :asking | asking toEnroll: 'theirs' ]).
	self provision: machine store as: 'node-5' number: 2.
	self back: machine.
	machine renewSoon.
	self assert: (self isBack: machine as: 'node-5').
	self deny: machine trust credential publicKey = first publicKey.
	self assert: authority contestedMachines isEmpty
]
