"A floor that rises while machines are at work (TESSERA §6.5.3, 'Epoch and floor', 'The size of a floor statement', 'Exclusion'; §6.5.4, 'Ending'; §6.5.5, 'Re-attestation'; TM7's slice 7g), in one process over loopback connections stepped in turn (TesseraIssuerTestCase).

The cases: a machine that stays on its channel is told of every epoch, opens again under its new credential before the floor passes the old one, and never enrolls; a revocation reaches every machine in reach, whose channels with the machine revoked end, and asked again under its key it changes nothing; a revocation that forces the floor up waits until every machine in reach has opened under the newest epoch, and no longer than it was told to; a session whose signer the floor passed is stated anew for its caller alone; the acts of an operator are for the callers that the authority was told of; a lease ends with its signer, and the next is asked for at once; and a further Task of a machine trusts what its loop does, and acts on a floor only once the loop has recorded it (TesseraSharedTrust)."
Class {
	#name : #TesseraRisingFloorTest,
	#superclass : #TesseraIssuerTestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraRisingFloorTest >> act: aName argument: anArgument key: aKey on: aLink [
	"What the authority answers to the operator's act asked for on aLink, as the wire reads it. Where the act raised the floor above the operator's own credential, its channel ended before the answer: its machine enrolls again and asks again under the same key, as TesseraAdministrator does."
	| answer |
	aLink write: (TesseraAuthorityWire actRequest: aName argument: anArgument key: aKey).
	answer := self answerOn: aLink.
	answer isNil ifFalse: [ ^ answer ].
	^ self act: aName argument: anArgument key: aKey on: (self channelOf: (self renewedStoreOf: 'keeper-of-keys'))
]

{ #category : #helpers }
TesseraRisingFloorTest >> answerOn: aLink [
	"The next answer on aLink, or nil where its channel ends before one."
	^ [ self nextOn: aLink ] on: NetError do: [ :e | e return: nil ]
]

{ #category : #helpers }
TesseraRisingFloorTest >> callerNamed: aName [
	"An open channel of a machine of that name, certified for the caller of that name."
	| store |
	self expect: aName roles: { TesseraTrustRecords caller: aName utf8Encoded }.
	store := self storeOf: aName number: 1.
	self assert: (self ask: store) isDone.
	^ self channelOf: store
]

{ #category : #helpers }
TesseraRisingFloorTest >> epochsOfChannels [
	"Under which epochs the machines on the authority's open channels opened them, sorted."
	^ (loop connections accepted collect: [ :each | each channel peer epoch ]) asArray sorted: [ :a :b | a <= b ]
]

{ #category : #helpers }
TesseraRisingFloorTest >> nextOn: aLink [
	| var payload |
	payload := nil.
	self stepUntil: [ (payload := aLink nextPayload) notNil ].
	^ TesseraAuthorityWire answerFrom: payload
]

{ #category : #helpers }
TesseraRisingFloorTest >> spare: aName [
	"The identity of a credential of a machine that is certified and never comes."
	| given |
	given := authority admit: aName utf8Encoded over: (self suite publicKeyOf: aName) roles: { self voter }.
	^ (TesseraCredential fromSigned: (given at: 3)) identity
]

{ #category : #tests }
TesseraRisingFloorTest >> testAMachineThatStaysIsToldOfEveryEpoch [
	"§6.5.3, 'Renewal' and 'Epoch and floor'; §6.5.4, 'Ending': nobody asks and nobody waits for an interval to pass; the channel under the old credential is replaced before the floor passes it."
	| first other keys |
	first := self stayingKeeperOf: 'node-4'.
	other := self stayingKeeperOf: 'node-5'.
	keys := keepers collect: [ :each | each trust credential publicKey ].
	2 to: 5 do: [ :epoch |
		self turnEpoch.
		self stepUntil: [ self epochsOfChannels = { epoch. epoch } and: [ first isStaying and: [ other isStaying ] ] ].
		keepers do: [ :each |
			self assert: each trust credential epoch equals: epoch.
			self assert: each trust floor signed equals: authority issuer floor signed.
			self assert: ((each trust authorities collect: [ :its | its epoch ]) asArray = { epoch. epoch - 1 }) ].
		self assert: authority issuer floor epoch equals: epoch - 1 ].
	self assert: (keepers collect: [ :each | each trust credential publicKey ]) asArray equals: keys asArray.
	self assert: lines isEmpty.
	self assert: authority contestedMachines isEmpty
]

{ #category : #tests }
TesseraRisingFloorTest >> testAMachineStaysOnItsNewestChannelAlone [
	"A path forgot the channel where a machine stays, and told nobody; the machine opened another and asks there (TM7's slice 7n). The authority closes the older one, tells the machine once of what changes, and does not count it as one that is still to come."
	| store links |
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	self assert: (self ask: store) isDone.
	links := (1 to: 2) collect: [ :i | | link |
		link := self channelOf: store.
		link write: TesseraAuthorityWire stayingRequest.
		self assert: (self nextOn: link) first equals: #renewed.
		link ].
	self assert: (self answerOn: links first) isNil.
	self assert: links last isOpen.
	self assert: (loop connections accepted count: [ :each | each peerMachine = 'node-4' utf8Encoded ]) equals: 1.
	self assert: loop behind isEmpty
]

{ #category : #tests }
TesseraRisingFloorTest >> testARevocationReachesEveryMachineInReach [
	"§6.5.3, 'Exclusion': the floor lists the credential, the machine's record is disabled with it, its channel ends, and the others hear of it at once. The same request again under its key changes nothing."
	| first other operator revoked answer sequence |
	first := self stayingKeeperOf: 'node-4'.
	other := self stayingKeeperOf: 'node-5'.
	operator := self callerNamed: 'keeper-of-keys'.
	authority obeying: #('keeper-of-keys').
	revoked := other trust credential.
	keepers remove: other.
	answer := self act: #revoke argument: revoked identity key: revoked identity on: operator.
	self assert: answer first equals: #account.
	self assert: ((answer at: 2) at: 3) equals: false.
	self assert: ((answer at: 2) at: 5) isEmpty.
	self stepUntil: [ first trust floor refuses: revoked ].
	self assert: first isStaying.
	self stepUntil: [ loop connections accepted noneSatisfy: [ :each | each channel peer machineId = 'node-5' utf8Encoded ] ].
	sequence := authority issuer floor sequence.
	self assert: (self act: #revoke argument: revoked identity key: revoked identity on: operator) first equals: #account.
	self assert: authority issuer floor sequence equals: sequence.
	self assert: (self act: #revoke argument: revoked identity key: #[1] on: operator) first equals: #refused.
	self assert: lines isEmpty
]

{ #category : #tests }
TesseraRisingFloorTest >> testARevocationThatRaisesTheFloorWaitsForThoseInReach [
	"§6.5.3, 'The size of a floor statement': the issuer moves its epoch on early, gives every machine that it can reach its credential there, and only then lets the floor drop the epoch that the revocations fill. Nobody in reach enrolls again."
	| first operator one two three var answer |
	first := self stayingKeeperOf: 'node-4'.
	operator := self callerNamed: 'keeper-of-keys'.
	authority obeying: #('keeper-of-keys').
	one := self spare: 'spare-1'.
	two := self spare: 'spare-2'.
	three := self spare: 'spare-3'.
	authority issuer period: TesseraProfile credentialRotationMicros bound: 2.
	keepers remove: first.
	{ one. two } do: [ :each | self assert: (self act: #revoke argument: each key: each on: operator) first equals: #account ].
	operator write: (TesseraAuthorityWire actRequest: #revoke argument: three key: three).
	50 timesRepeat: [ loop pass. all do: [ :each | each step ] ].
	self assert: operator nextPayload isNil.
	self assert: authority issuer epoch equals: 2.
	self assert: authority issuer floor epoch < 2.
	self assert: loop behind notEmpty.
	keepers add: first.
	self assert: (self answerOn: operator) isNil.
	answer := self act: #revoke argument: three key: three on: (self channelOf: (self renewedStoreOf: 'keeper-of-keys')).
	self assert: answer first equals: #account.
	self assert: ((answer at: 2) at: 7) equals: 2.
	self assert: authority issuer floor revoked size <= 2.
	self stepUntil: [ first trust floor epoch = 2 and: [ first isStaying ] ].
	self assert: first trust credential epoch equals: 2.
	self assert: lines isEmpty
]

{ #category : #tests }
TesseraRisingFloorTest >> testARevocationDoesNotWaitForAMachineThatIsSilent [
	"§6.5.3, 'The size of a floor statement'; §7.10, 'Ordinary revocation': a machine in reach that does not ask is waited for no longer than the opening deadline after the revocation that forces the rise, here a millisecond in its place: the floor passes it, its channel ends, and it enrolls again by itself over the key it has."
	| first operator one two three key answer |
	self assert: (loop instVarNamed: 'reachMicros') equals: TesseraProfile openingDeadlineMicros.
	first := self stayingKeeperOf: 'node-4'.
	key := first trust credential publicKey.
	operator := self callerNamed: 'keeper-of-keys'.
	authority obeying: #('keeper-of-keys').
	loop waitForMachines: 1000.
	one := self spare: 'spare-1'.
	two := self spare: 'spare-2'.
	three := self spare: 'spare-3'.
	authority issuer period: TesseraProfile credentialRotationMicros bound: 2.
	keepers remove: first.
	all remove: first connections.
	{ one. two } do: [ :each | self act: #revoke argument: each key: each on: operator ].
	self assert: loop behind size equals: 1.
	answer := self act: #revoke argument: three key: three on: operator.
	self assert: ((answer at: 2) at: 7) equals: 2.
	keepers add: first.
	all add: first connections.
	self stepUntil: [ first isStaying and: [ first trust credential epoch = 2 ] ].
	self assert: first trust credential publicKey equals: key.
	self assert: authority contestedMachines isEmpty
]

{ #category : #tests }
TesseraRisingFloorTest >> testASessionIsStatedAnewForItsCaller [
	"§6.5.5, 'Re-attestation': the statement under the earlier credential verifies no more; the authority states the same session under the one it holds now, for the caller it issued it to, as long as it is open."
	| var bob var other session before after signer |
	bob := self callerNamed: 'bob'.
	other := self callerNamed: 'eve'.
	bob write: (TesseraAuthorityWire sessionRequest: 'bob').
	before := TesseraStatement fromSigned: ((self nextOn: bob) at: 2).
	session := before body first.
	signer := authority credential.
	before verifiedWith: self suite signer: signer floor: authority issuer floor roleKind: 2.
	self turnEpoch; turnEpoch.
	self should: [ before verifiedWith: self suite signer: signer floor: authority issuer floor roleKind: 2 ] raise: TesseraTrustRefused.
	bob := self channelOf: (self renewedStoreOf: 'bob').
	bob write: (TesseraAuthorityWire attestRequest: 'bob' session: session).
	after := TesseraStatement fromSigned: ((self nextOn: bob) at: 2).
	self assert: after body = before body.
	after verifiedWith: self suite signer: authority credential floor: authority issuer floor roleKind: 2.
	other := self channelOf: (self renewedStoreOf: 'eve').
	other write: (TesseraAuthorityWire attestRequest: 'eve' session: session).
	self assert: (self nextOn: other) first equals: #refused.
	other write: (TesseraAuthorityWire attestRequest: 'bob' session: session).
	self assert: (self nextOn: other) first equals: #refused.
	authority closeSession: session requestedBy: 'bob' utf8Encoded.
	bob write: (TesseraAuthorityWire attestRequest: 'bob' session: session).
	self assert: (self nextOn: bob) first equals: #refused
]

{ #category : #helpers }
TesseraRisingFloorTest >> renewedStoreOf: aName [
	"The caller's machine, whose credential the floor passed, enrolled again under the secret it has, from a store that lost nothing but its journal."
	| store |
	store := self storeOf: aName number: 1.
	self assert: (self ask: store) isDone.
	^ store
]

{ #category : #tests }
TesseraRisingFloorTest >> testTheActsOfAnOperator [
	"§6.3, §6.5.3: for the callers alone that the authority was told of; this machine's own credential and record are no operator's; a departure in good order leaves the credential to the floor, and only once none stands is the machine provisioned again, under a higher number; and its secret stays on this machine."
	| first var operator stranger var answer disk |
	first := self stayingKeeperOf: 'node-4'.
	operator := self callerNamed: 'keeper-of-keys'.
	stranger := self callerNamed: 'eve'.
	self assert: (self act: #account argument: 'node-4' utf8Encoded key: #[] on: operator) first equals: #refused.
	authority obeying: #('keeper-of-keys').
	self assert: (self act: #account argument: 'node-4' utf8Encoded key: #[] on: stranger) first equals: #refused.
	answer := self act: #account argument: 'node-4' utf8Encoded key: #[] on: operator.
	self assert: ((answer at: 2) copyFrom: 1 to: 4) asArray = { 'node-4' utf8Encoded. 1. true. false }.
	self assert: ((answer at: 2) at: 5) size equals: 1.
	self assert: (self act: #account argument: 'node-9' utf8Encoded key: #[] on: operator) first equals: #refused.
	self assert: (self act: #exclude argument: 'authority' utf8Encoded key: #[] on: operator) first equals: #refused.
	self assert: (self act: #revoke argument: authority credential identity key: #[1] on: operator) first equals: #refused.
	answer := self act: #exclude argument: 'node-4' utf8Encoded key: #[] on: operator.
	self assert: ((answer at: 2) at: 3) equals: false.
	self assert: ((answer at: 2) at: 5) size equals: 1.
	self assert: first isStaying.
	self assert: (self act: #expect argument: { 'node-4' utf8Encoded. { self voter } } key: #[] on: operator) first equals: #refused.
	disk := TesseraMemoryDisk empty.
	loop provisioningBy: (TesseraTrustSetup disk: disk suite: self suite).
	self assert: (self act: #expect argument: { 'node-4' utf8Encoded. { self voter } } key: #[] on: operator) first equals: #refused.
	keepers remove: first.
	self turnEpoch; turnEpoch.
	self stepUntil: [ (self standingOf: 'node-4') = 0 and: [ loop connections openCount = 0 ] ].
	operator := self channelOf: (self renewedStoreOf: 'keeper-of-keys').
	answer := self act: #expect argument: { 'node-4' utf8Encoded. { self voter } } key: #[] on: operator.
	self assert: ((answer at: 2) copyFrom: 2 to: 3) asArray = { 2. true }.
	self assert: (((answer at: 2) at: 9) utf8Decoded includesSubstring: 'node-4.p2').
	self assert: (disk sizeOf: 'node-4.prov') notNil.
	self provision: first store as: 'node-4' number: 2.
	self assert: (self ask: first store) isDone.
	self assert: (self standingOf: 'node-4') equals: 1
]

{ #category : #tests }
TesseraRisingFloorTest >> testALeaseEndsWithItsSigner [
	"§6.4.3, 'A lease whose signer is refused': a lease goes on while the credential that signed it stands, beside a newer one of the authority; once the floor passes it, it has ended, and the next request is due at once."
	| holder var request grant earlier |
	earlier := authority credentialBytes.
	holder := TesseraLeaseHolder machine: 'node-1' utf8Encoded group: 1 servingEpoch: 1 suite: self suite credential: authority credentialBytes floor: authority floorBytes bootNonce: 7.
	request := holder requestDue.
	authority closeExpiredAt: loop reading.
	grant := [ :its |
		authority requestLease: its at: loop reading.
		((authority commitGrants: (authority proposeGrantsAt: loop reading) at: loop reading) detect: [ :each | (each at: 2) = (its at: 3) ]) at: 3 ].
	self assert: (holder take: (grant value: request)).
	self turnEpoch.
	self assert: (holder floor: authority floorBytes credentials: { authority credentialBytes. earlier }).
	self assert: holder isLive.
	self turnEpoch.
	self deny: (holder floor: authority floorBytes credentials: { authority credentialBytes }).
	self deny: holder isLive.
	request := holder requestDue.
	self assert: request notNil.
	self assert: (holder take: (grant value: request)).
	self assert: holder isLive
]

{ #category : #tests }
TesseraRisingFloorTest >> testAFurtherTaskLearnsWhatTheLoopLearns [
	"A machine's credential, its floor and the authority's credentials reach the Task that serves its callers, a change at a time, and nothing where nothing changed."
	| first shared ends theirs |
	first := self stayingKeeperOf: 'node-4'.
	shared := TesseraSharedTrust of: first trust.
	ends := shared ends.
	theirs := TesseraSharedTrust task: ends suite: self suite.
	self assert: theirs first credential signed equals: first trust credential signed.
	2 to: 4 do: [ :epoch |
		self turnEpoch.
		self stepUntil: [ first trust credential epoch = epoch and: [ first isStaying ] ].
		shared step; step.
		(theirs at: 2) value.
		self assert: theirs first credential signed equals: first trust credential signed.
		self assert: theirs first floor signed equals: first trust floor signed.
		self assert: (theirs first authorities collect: [ :each | each signed ]) = (first trust authorities collect: [ :each | each signed ]) ].
	shared step.
	self assert: (SharedQueue on: (ends at: 2)) isEmpty
]

{ #category : #tests }
TesseraRisingFloorTest >> testAFloorThatACallerBringsIsRecordedFirst [
	"§6.5.3, §6.5.4: a machine acts on no floor that it would not hold after a stop. The Task that met one gives it to the loop and waits; without the loop the opening is refused."
	| store shared ends brought issuer task held later second |
	"The first turn of the epoch raises no floor."
	self expect: 'node-4'.
	store := self storeOf: 'node-4' number: 1.
	self assert: (self ask: store) isDone.
	shared := TesseraSharedTrust of: store trust.
	ends := shared ends.
	issuer := authority issuer signedIssuer.
	held := store trust floor sequence.
	self turnEpoch; turnEpoch.
	brought := authority issuer floor signed.
	task := Task execute: [ | its |
		its := (TesseraSharedTrust task: ends suite: TesseraDigestSuite new) first.
		its meetFloor: brought issuer: (its issuerFrom: issuer).
		its floor sequence ].
	[ task observation isPending ] whileTrue: [
		shared step.
		SystemClock sleepMillis: 1 ].
	self assert: task value equals: held + 1.
	self assert: store trust floor signed equals: brought.
	self turnEpoch.
	later := authority issuer floor signed.
	second := Task execute: [ | its |
		its := (TesseraSharedTrust task: ends suite: TesseraDigestSuite new) first.
		[ its meetFloor: later issuer: (its issuerFrom: issuer). #met ] on: TesseraTrustRefused do: [ :e | e return: #refused ] ].
	self assert: second value equals: #refused
]
