"What a floor that rises must not do or leave undone where things meet badly (TESSERA §6.3, §6.4.3, §6.5.3, §6.5.4, §6.5.5; TM7's slice 7g, from its review), over the deployment of TesseraRisingFloorTest.

The cases: a lease and a home's statements end with their signer though the machine knows no later credential of the authority; a replica that starts again from a copy of its home trusts what its machine does; of revocations that wait together each waits for the machines in reach before its own rise, and none is carried out for an operator whom an earlier one revoked; an act refused for its key changes nothing; a machine is expected by a name that files can have, and files that cannot be written do not end the authority; the callers' Task passes over what the loop handed it before a floor that the Task met; and its failure is the loop's."
Class {
	#name : #TesseraFloorFaultsTest,
	#superclass : #TesseraRisingFloorTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraFloorFaultsTest class >> testSelectors [
	"My own cases alone, not those of my superclass."
	^ #(#testAFloorEndsALeaseWhoseNextSignerIsUnknown #testARevokedSignerEndsALease #testACopyLeavesTheTrustAsItIs #testRevocationsThatWaitTogether #testAnOperatorRevokedMeanwhileIsNotObeyed #testARefusedKeyChangesNothing #testAMachineIsExpectedByAUsableName #testFilesThatCannotBeWritten #testAHandOverOlderThanTheFloorIsPassedOver #testTheFailureOfTheCallersTaskIsTheLoops)
]

{ #category : #helpers }
TesseraFloorFaultsTest >> leasedOver: aKeeper [
	"{ a node's loop over aKeeper's connections. its voter's lease holder, with a live lease that the loop told what the machine trusts }."
	| node holder request grant |
	node := TesseraNodeLoop
		address: (TesseraNodeAddress node: 1 inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife)
		peers: #(2 3)
		group: 'group-f' utf8Encoded
		store: (TesseraFileStore node: 1 disk: TesseraMemoryDisk empty quota: 64 * 1024 * 1024)
		home: nil
		timing: TesseraNodeLoop defaultTiming.
	node connections: aKeeper connections machines: TesseraTestDeployment voters group: 1.
	holder := TesseraLeaseHolder machine: 'node-1' utf8Encoded group: 1 servingEpoch: 1 suite: self suite credential: authority credentialBytes floor: authority floorBytes bootNonce: 7.
	node lease: holder authority: TesseraTestDeployment authorityMachine port: port.
	request := holder requestDue.
	authority closeExpiredAt: loop reading.
	authority requestLease: request at: loop reading.
	grant := ((authority commitGrants: (authority proposeGrantsAt: loop reading) at: loop reading) detect: [ :each | (each at: 2) = (request at: 3) ]) at: 3.
	self assert: (holder take: grant).
	node tellTrust.
	self assert: holder isLive.
	^ { node. holder }
]

{ #category : #helpers }
TesseraFloorFaultsTest >> obeyedOverAFullList: someNames [
	"The issuer's list holds two revocations and is full, the present epoch is the second, and node-4 stays: { its keeper. an operator's channel for each of someNames. two credentials to revoke }."
	| first var operator var spares |
	first := self stayingKeeperOf: 'node-4'.
	someNames do: [ :each | operator := self callerNamed: each ].
	authority obeying: someNames.
	authority issuer period: TesseraProfile credentialRotationMicros bound: 2.
	spares := { self spare: 'spare-1' }.
	self act: #revoke argument: spares first key: spares first on: operator.
	self assert: authority issuer epoch equals: 2.
	spares := spares , { self spare: 'spare-2'. self spare: 'spare-3'. self spare: 'spare-4' }.
	operator := self channelOf: (self renewedStoreOf: someNames last).
	self act: #revoke argument: (spares at: 2) key: (spares at: 2) on: operator.
	self stepUntil: [ first isStaying and: [ first trust credential epoch = 2 ] ].
	self assert: authority issuer floor epoch equals: 1.
	^ { first. someNames collect: [ :each | self channelOf: (self renewedStoreOf: each) ]. spares copyFrom: 3 to: 4 }
]

{ #category : #helpers }
TesseraFloorFaultsTest >> askHome: aHome to: aSelector with: someArguments [
	^ (aHome request: aSelector withArguments: someArguments asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraFloorFaultsTest >> sharedBehind: aBlock [
	"The callers' server in one process with the loop's end: aBlock is valued with both ends and the machine's trust after the loop handed over an epoch that the Task has not taken; { the loop's end. the Task's trust. the server }."
	| first shared theirs server |
	first := self stayingKeeperOf: 'node-4'.
	shared := TesseraSharedTrust of: first trust.
	theirs := TesseraSharedTrust task: shared ends suite: self suite.
	self turnEpoch.
	self stepUntil: [ first trust credential epoch = 2 and: [ first isStaying ] ].
	shared step.
	self turnEpoch.
	self stepUntil: [ first trust floor epoch = 2 ].
	shared step.
	aBlock value: theirs first.
	server := TesseraNodeServer homes: #() group: 1 connections: (TesseraConnections trust: theirs first).
	server eachPass: (theirs at: 2).
	server pass.
	shared step.
	server pass.
	self assert: theirs first credential signed equals: first trust credential signed.
	self assert: theirs first floor signed equals: first trust floor signed.
	server connections close
]

{ #category : #tests }
TesseraFloorFaultsTest >> testAFloorEndsALeaseWhoseNextSignerIsUnknown [
	"§6.4.3, 'A lease whose signer is refused': a peer brings the floor to a machine that does not reach the authority and so knows no later credential of it."
	| keeper leased trust |
	keeper := self stayingKeeperOf: 'node-1'.
	leased := self leasedOver: keeper.
	keepers remove: keeper.
	self turnEpoch; turnEpoch.
	trust := keeper trust.
	trust meetFloor: authority floorBytes issuer: (trust issuerFrom: authority issuer signedIssuer).
	self assert: trust floor epoch equals: 2.
	self assert: trust authorities isEmpty.
	leased first tellTrust.
	self deny: (leased at: 2) isLive
]

{ #category : #tests }
TesseraFloorFaultsTest >> testARevokedSignerEndsALease [
	"The same where the floor lists the authority's credential and the machine's own goes on standing."
	| keeper leased trust revoking |
	keeper := self stayingKeeperOf: 'node-1'.
	leased := self leasedOver: keeper.
	keepers remove: keeper.
	trust := keeper trust.
	revoking := self suite
		signRecord: (TesseraTrustRecords floorSuite: 1 deployment: 'shop' utf8Encoded lineage: 1 sequence: trust floor sequence + 1 epoch: 1 revoked: { authority credential identity } retiredSuites: #())
		key: TesseraTrustSuite issuerKeyName.
	trust meetFloor: revoking issuer: (trust issuerFrom: authority issuer signedIssuer).
	self assert: keeper store isCertified.
	self deny: (trust floor refuses: trust credential).
	leased first tellTrust.
	self deny: (leased at: 2) isLive
]

{ #category : #tests }
TesseraFloorFaultsTest >> testACopyLeavesTheTrustAsItIs [
	"§6.5.3, 'Epoch and floor': the floor only rises. A replica behind a compacted log installs a copy of its home; the floor and the authority's credentials that its machine told it stay, and with none told beside a floor, those that it refuses are gone."
	| configuration log spawn home replica earlier later before copy |
	configuration := TesseraNodeMain configurationFromFacts: (authority deploymentFactsOf: 1) index: 1 root: #TesseraStock classes: #(#TesseraStock) trust: (TesseraTestDeployment trustOf: 'node-1' deployment: 'shop').
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'copied log'; arguments: configuration group ])) reference.
	spawn := [ :name | (Actor spawn: TesseraCopiedHome with: (ActorSpec build: [ :spec | spec name: name; arguments: { configuration. log } asReadOnlyCopy ])) reference ].
	home := spawn value: 'copied home'.
	replica := spawn value: 'copied replica'.
	earlier := authority issueSessionTo: 'alice' utf8Encoded.
	(home request: #open) observation value.
	(replica request: #recover) observation value.
	self assert: (self askHome: replica to: #verifies: with: { earlier }).
	self turnEpoch; turnEpoch.
	later := authority issueSessionTo: 'alice' utf8Encoded.
	before := self askHome: replica to: #toldOf: with: { { authority floorBytes. { authority credentialBytes } asReadOnlyCopy } asReadOnlyCopy }.
	self assert: (before at: 2) equals: 2.
	(home request: #query: with: (TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: ((home request: #rootReference) observation value) oid) operation: (TesseraRecords sendOperation: #count) arguments: #() declared: #()))) observation value.
	copy := (home request: #contentBytes) observation value.
	self assert: ((home request: #applied) observation value) > ((replica request: #applied) observation value).
	self assert: (self askHome: replica to: #beginAgainFrom: with: { copy }) equals: ((home request: #applied) observation value).
	self assert: ((replica request: #trusted) observation value) = before.
	self assert: (self askHome: replica to: #verifies: with: { later }).
	self deny: (self askHome: replica to: #verifies: with: { earlier }).
	self askHome: home to: #toldOf: with: { { authority floorBytes. #() } asReadOnlyCopy }.
	self deny: (self askHome: home to: #verifies: with: { earlier })
]

{ #category : #tests }
TesseraFloorFaultsTest >> testRevocationsThatWaitTogether [
	"§6.5.3, 'The size of a floor statement': two revocations over a full list, asked at once. The first raises the floor to the second epoch, the second to the third, and only once the machine in reach has opened under that one: it never enrolls."
	| made operator spares |
	made := self obeyedOverAFullList: #('keeper-of-keys').
	operator := (made at: 2) first.
	spares := made at: 3.
	spares do: [ :each | operator write: (TesseraAuthorityWire actRequest: #revoke argument: each key: each) ].
	self stepUntil: [ authority issuer floor epoch = 3 ].
	self assert: (authority issuer machineOfCredential: (spares at: 2)) isNil.
	self assert: (self standingOf: 'node-4') equals: 1.
	self stepUntil: [ made first isStaying and: [ made first trust floor epoch = 3 ] ].
	self assert: made first trust credential epoch equals: 3.
	self assert: lines isEmpty
]

{ #category : #tests }
TesseraFloorFaultsTest >> testAnOperatorRevokedMeanwhileIsNotObeyed [
	"§6.5.4, 'Ending': a machine acts on nothing from a peer that the floor refuses, not on a record that had arrived. Two operators' revocations wait; the first ends the second operator."
	| made good stolen theirs spares |
	made := self obeyedOverAFullList: #('keeper-of-keys' 'eve').
	good := (made at: 2) first.
	stolen := (made at: 2) at: 2.
	theirs := stolen channel own identity.
	spares := made at: 3.
	good write: (TesseraAuthorityWire actRequest: #revoke argument: theirs key: theirs).
	stolen write: (TesseraAuthorityWire actRequest: #revoke argument: spares first key: spares first).
	self assert: (self answerOn: stolen) isNil.
	self assert: (authority issuer machineOfCredential: theirs) isNil.
	50 timesRepeat: [ loop pass. all do: [ :each | each step ]. keepers do: [ :each | each step ] ].
	self deny: (authority issuer isDone: { #revoke. spares first } caller: 'eve' utf8Encoded key: spares first).
	self assert: authority issuer floor epoch equals: 2
]

{ #category : #tests }
TesseraFloorFaultsTest >> testARefusedKeyChangesNothing [
	"§6.3: a key that names another act is refused before anything is done, over a full list too."
	| made var operator spares answer |
	made := self obeyedOverAFullList: #('keeper-of-keys').
	operator := (made at: 2) first.
	spares := made at: 3.
	self act: #revoke argument: spares first key: spares first on: operator.
	operator := self channelOf: (self renewedStoreOf: 'keeper-of-keys').
	answer := self act: #revoke argument: (spares at: 2) key: spares first on: operator.
	self assert: answer first equals: #refused.
	self assert: (authority issuer enrollmentOf: 'spare-4' utf8Encoded) isEnabled
]

{ #category : #tests }
TesseraFloorFaultsTest >> testAMachineIsExpectedByAUsableName [
	"A name that no file can have is refused, and nothing is recorded; so are bytes that are no text."
	| operator |
	operator := self callerNamed: 'keeper-of-keys'.
	authority obeying: #('keeper-of-keys').
	loop provisioningBy: (TesseraTrustSetup disk: TesseraMemoryDisk empty suite: self suite).
	{ 'node 9' utf8Encoded. '../node' utf8Encoded. '.node' utf8Encoded. #[]. #[255 254]. (Array new: 101 withAll: 65) asByteArray } do: [ :each | | answer |
		answer := self act: #expect argument: { each. { self voter } } key: #[] on: operator.
		self assert: answer first equals: #refused.
		self assert: (authority issuer enrollmentOf: each) isNil ].
	self should: [ (TesseraTrustSetup disk: TesseraMemoryDisk empty suite: self suite) expect: 'node/9' roles: { self voter } by: authority ] raise: TesseraAuthorityRefused.
	self assert: (self act: #expect argument: { 'Node_9.a-b' utf8Encoded. { self voter } } key: #[] on: operator) first equals: #account
]

{ #category : #tests }
TesseraFloorFaultsTest >> testFilesThatCannotBeWritten [
	"The authority goes on; the operator is told, and the same act asked again writes them under the same number."
	| operator disk var answer |
	operator := self callerNamed: 'keeper-of-keys'.
	authority obeying: #('keeper-of-keys').
	disk := TesseraStoppingDisk empty.
	disk changesLeft: 0.
	loop provisioningBy: (TesseraTrustSetup disk: disk suite: self suite).
	answer := self act: #expect argument: { 'node-9' utf8Encoded. { self voter } } key: #[] on: operator.
	self assert: answer first equals: #refused.
	self assert: (answer last includesSubstring: 'provisioned node-9 under number 1').
	disk changesLeft: nil.
	answer := self act: #expect argument: { 'node-9' utf8Encoded. { self voter } } key: #[] on: operator.
	self assert: answer first equals: #account.
	self assert: ((answer at: 2) at: 2) equals: 1.
	self assert: (disk sizeOf: 'node-9.prov') notNil
]

{ #category : #tests }
TesseraFloorFaultsTest >> testAHandOverOlderThanTheFloorIsPassedOver [
	"The loop hands over an epoch and records the floor after it; a caller brings that floor to the Task before the Task took the hand-over. The Task goes on, and holds what the machine does after the loop's next pass; so it does without the caller."
	self sharedBehind: [ :trust | trust meetFloor: authority floorBytes issuer: (trust issuerFrom: authority issuer signedIssuer) ]
]

{ #category : #tests }
TesseraFloorFaultsTest >> testTheFailureOfTheCallersTaskIsTheLoops [
	"A node whose callers nobody serves any more ends, and does not look well to its group."
	| shared task ended |
	shared := TesseraSharedTrust of: (self stayingKeeperOf: 'node-4') trust.
	ended := Task execute: [ 1 ].
	ended observation value.
	shared watch: ended.
	shared step; step.
	task := Task execute: [ Error signal: 'no more callers' ].
	[ task observation isPending ] whileTrue: [ SystemClock sleepMillis: 1 ].
	shared watch: task.
	self should: [ shared step ] raise: Error.
	shared step
]
