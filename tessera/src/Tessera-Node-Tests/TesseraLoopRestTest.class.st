"How long a node's loop rests between two passes (TesseraNodeLoop class >> run:, restMillis): not at all while something is under way, else until the first of its deadlines, quietMillis at most; and that no lease hangs on it (TESSERA §6.4.3). One loop alone, whose voter is the only one of its group and leads; the test sets the loop's clock and its lease holder's timer, so that nothing waits but where a test says so."
Class {
	#name : #TesseraLoopRestTest,
	#superclass : #TestCase,
	#instVars : [ 'loop', 'inbox', 'connections', 'timer', 'began', 'address' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraLoopRestTest >> setUp [
	"The loop's clock begins at 0, and the voter leads from 200 s on, so that its next heartbeat is due at 250 s and nothing but the look at the channels once a second is due before."
	| actions |
	address := TesseraNodeAddress node: 1 inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife.
	inbox := SharedQueue on: address inbox.
	connections := TesseraConnections trust: (TesseraTestDeployment trustOf: 'node-1' deployment: 'rest').
	timer := OrderedCollection with: 0.
	loop := TesseraNodeLoop
		address: address
		peers: #()
		group: 'group-r' utf8Encoded
		store: (TesseraFileStore node: 1 disk: TesseraMemoryDisk empty quota: 64 * 1024 * 1024)
		home: nil
		timing: #(100000 200000 50000 64).
	loop connections: connections machines: TesseraTestDeployment voters group: 1.
	actions := OrderedCollection new.
	loop raft timeout: 200000 random: (TesseraSeededRandom seed: 7) into: actions.
	loop perform: actions.
	self assert: loop raft isLeader.
	began := loop now.
	self quieten
]

{ #category : #helpers }
TesseraLoopRestTest >> quieten [
	"Nothing was asked or told for stirredMillis, and the channels were looked at just now."
	loop instVarNamed: 'notified' put: loop raft commitIndex.
	loop instVarNamed: 'stirredAt' put: loop now - TesseraNodeLoop stirredMillis.
	connections instVarNamed: 'tendDueAt' put: 0.
	connections step
]

{ #category : #helpers }
TesseraLoopRestTest >> assertRest: aDeadline [
	"The loop rests until aDeadline, in milliseconds from when it was set, and that is the shortest which the test set: no longer, and no shorter than by what passed since the test began, however slow the machine is (2 ms for the rounding)."
	| rest passed |
	rest := loop restMillis.
	passed := loop now - began.
	self assert: (rest <= aDeadline and: [ rest >= (aDeadline - passed - 2) ]) description: 'a rest of ' , rest printString , ' for a deadline in ' , aDeadline printString , ', ' , passed printString , ' ms after the beginning'
]

{ #category : #helpers }
TesseraLoopRestTest >> leaseOf: aDuration [
	"The loop's voter under a lease of aDuration microseconds that begins now on the test's timer; the authority grants each further one as soon as the loop asks. Answers the holder."
	| authority holder grant |
	authority := TesseraAuthority new setDeployment: 'rest' utf8Encoded machines: TesseraTestDeployment voters lease: aDuration journal: TesseraAuthorityJournal inMemory.
	holder := TesseraLeaseHolder
		machine: 'node-1' utf8Encoded
		group: 1
		servingEpoch: 1
		suite: TesseraOpenSuite open
		credential: authority credentialBytes
		floor: authority floorBytes
		bootNonce: 7.
	grant := [ :id | | reading |
		reading := timer first.
		authority requestLease: { 'node-1' utf8Encoded. 1. id } at: reading.
		loop authorityAnswered: { #grant. id. ((authority commitGrants: (authority proposeGrantsAt: reading) at: reading) detect: [ :each | (each at: 2) = id ]) at: 3 } ].
	holder timer: [ timer first ].
	loop instVarNamed: 'holder' put: holder.
	loop raft fence: holder.
	loop instVarNamed: 'authority' put: (TesseraOpenLinkStub answering: [ grant value: (holder instVarNamed: 'requests') last first ]).
	loop serviceLease.
	self assert: holder isLive.
	^ holder
]

{ #category : #tests }
TesseraLoopRestTest >> testTheRegistrationOfABackupComesToAnEnd [
	"Asked of an authority that never answers: whoever waits is told so once registeringMillis have passed, where another registration is asked for meanwhile, once the channel that carried the question has ended, and at once where it never went out. An answer that comes after that is nobody's; neither is one about another backup, or a refusal that names a request of the voter's. Where the voter holds no leases, and where the machine's key cannot sign, the answer comes at once. (TM9's slice 9g2.)"
	| backup digest var asked ask var cells passed |
	digest := TesseraSha384 digestOf: 'a copy' utf8Encoded.
	backup := TesseraBackupRecord suite: 0 profile: 'MT' deployment: 'rest' utf8Encoded lineage: 1 group: 1 base: { 0. 0 } position: { 5. 1 } homes: { { 1. 1. 5. 5. digest } } entriesDigest: digest.
	ask := [ | cell |
		cell := SharedQueue new: 1.
		loop registerBackup: backup bytes reply: cell reference.
		cell ].
	self assert: ask value next equals: #unreachable.
	self leaseOf: 100000000.
	asked := 0.
	loop instVarNamed: 'authority' put: (TesseraOpenLinkStub answering: [ asked := asked + 1 ]).
	cells := (1 to: 2) collect: [ :i | ask value ].
	self assert: asked equals: 2.
	self assert: cells first next equals: #unreachable.
	loop readAuthority.
	loop authorityAnswered: { #step. #register. digest }.
	loop authorityAnswered: { #refused. #[1 2 3]. 'a lease' }.
	self assert: cells last isEmpty.
	passed := loop instVarNamed: 'registering'.
	self assert: ((passed at: 3) - loop now between: TesseraNodeLoop registeringMillis - 5000 and: TesseraNodeLoop registeringMillis).
	loop instVarNamed: 'registering' put: { passed first. passed at: 2. loop now. passed last }.
	loop readAuthority.
	self assert: cells last next equals: #unreachable.
	loop authorityAnswered: { #step. #register. backup digest }.
	loop authorityAnswered: { #refused. nil. 'too late' }.
	self assert: cells last isEmpty.
	cells := { ask value }.
	loop authorityAnswered: { #step. #register. backup digest }.
	self assert: cells first next equals: #registered.
	cells := { ask value }.
	loop authorityAnswered: { #refused. nil. 'no such group' }.
	self assert: cells first next equals: 'no such group'.
	cells := { ask value }.
	loop authorityAnswered: { #refused. TesseraAuthorityWire nameOfStep: #show. 'of another step' }.
	self assert: cells first isEmpty.
	loop authorityAnswered: { #refused. TesseraAuthorityWire nameOfStep: #register. 'no such group' }.
	self assert: cells first next equals: 'no such group'.
	(loop instVarNamed: 'authority') answer: [ false ].
	self assert: ask value next equals: #unreachable.
	(loop instVarNamed: 'authority') answer: [ true ].
	cells := { ask value }.
	loop readAuthority.
	self assert: cells first isEmpty.
	(loop instVarNamed: 'authority') close.
	loop readAuthority.
	self assert: cells first next equals: #unreachable.
	self assert: (loop wordOnBackup: backup bytes) notNil.
	{ { 'another'. 1. 1 }. { 'rest'. 2. 1 }. { 'rest'. 1. 2 } } do: [ :its |
		self assert: (loop wordOnBackup: (TesseraBackupRecord suite: 0 profile: 'MT' deployment: its first utf8Encoded lineage: (its at: 2) group: its last base: { 0. 0 } position: { 5. 1 } homes: { { 1. 1. 5. 5. digest } } entriesDigest: digest) bytes) isNil ].
	self assert: (loop wordOnBackup: #[1 2 3]) isNil.
	connections trust instVarNamed: 'suite' put: (TesseraKeyRingSuite over: Set new).
	self assert: (loop wordOnBackup: backup bytes) isNil.
	self assert: ask value next equals: #unreachable
]

{ #category : #tests }
TesseraLoopRestTest >> testAStoppedVoterDoesNotSayThatItRuns [
	"Its disk is full, say: it writes and votes no more. It does not show its storage, by which the authority takes its place for one that is filled, and asks for no lease, which shows as much."
	| var link actions |
	self leaseOf: 100000000.
	link := TesseraOpenLinkStub answering: [ nil ].
	loop instVarNamed: 'authority' put: link.
	timer at: 1 put: timer first + 60000000.
	loop instVarNamed: 'leaseDueAt' put: 0.
	loop serviceLease.
	self assert: link written notNil description: 'it asks for the next lease while it runs'.
	link := TesseraOpenLinkStub answering: [ nil ].
	loop instVarNamed: 'authority' put: link.
	timer at: 1 put: timer first + 20000000.
	loop showing: (ByteBuffer new: 16 withAll: 7) asByteArray.
	loop raft store stopWith: 'the disk is full'.
	actions := OrderedCollection new.
	loop raft stopInto: actions.
	loop perform: actions.
	self assert: loop raft role equals: #stopped.
	loop instVarNamed: 'leaseDueAt' put: 0.
	loop showStorage; serviceLease.
	self assert: link written isNil.
	self quieten.
	self assert: loop restMillis > 0 description: 'the lease that it asks for no more keeps the loop from no rest'
]

{ #category : #tests }
TesseraLoopRestTest >> testTheLeaderAsksForOrders [
	"In a later lineage, once it is in service: every showingMillis, on the channel to the authority, and while it leads. An order goes to the home that it names, and the home's result back at once, which asks for the next one. (TM9's slice 9g5.)"
	| link replica digest request |
	link := TesseraOpenLinkStub answering: [ nil ].
	loop instVarNamed: 'authority' put: link.
	request := [ :result | { #step:. { { #orders. { 1. result }. ByteArray new } } } ].
	loop askForOrders.
	self assert: link written isNil description: 'there is nothing to order where nothing was restored'.
	loop showing: (ByteBuffer new: 16 withAll: 7) asByteArray; askForOrders.
	self assert: link written isNil description: 'not before the lineage is in service'.
	loop instVarNamed: 'showing' put: nil.
	loop askForOrders.
	self assert: (TesseraAuthorityWire requestFrom: link written) equals: (request value: nil).
	link write: nil.
	loop askForOrders.
	self assert: link written isNil.
	replica := TesseraKeepingReplica spawn.
	loop instVarNamed: 'homes' put: { { nil. replica } }.
	loop authorityAnswered: { #step. #orders. nil }.
	self assert: (replica request: #keptCount) observation value equals: 0.
	loop authorityAnswered: { #step. #orders. { 1. #[1 2 3] } }.
	self assert: (replica request: #lastKept) observation value equals: #[1 2 3].
	digest := TesseraSha384 digestOf: #[1 2 3].
	address newPort settled: { 1. digest. #[9] } asReadOnlyCopy.
	loop pass.
	self assert: (TesseraAuthorityWire requestFrom: link written) equals: (request value: { 1. digest. #[9] }).
	address newPort settled: { 1. digest. ByteArray new: 9000000 } asReadOnlyCopy.
	loop pass.
	self assert: ((((TesseraAuthorityWire requestFrom: link written) at: 2) first at: 2) last) last = (TesseraTce encode: { 2. 'its result fits no frame' utf8Encoded }) description: 'one that fits no frame would end the node, and the next that leads'.
	link write: nil.
	loop instVarNamed: 'ordersDueAt' put: 0.
	loop raft store stopWith: 'the disk is full'.
	loop raft stopInto: OrderedCollection new.
	loop askForOrders.
	self assert: link written isNil description: 'it leads no more'
]

{ #category : #tests }
TesseraLoopRestTest >> testTheStorageIsShownUntilTheLineageIsInService [
	"At once and then every showingMillis, on the channel to the authority. Each statement of the fences that verifies goes to the node's homes, and the one that says that the lineage is in service is the last that is asked for. (§6.4.3; TM9's slice 9g3.)"
	| link storage issuer replica word others kept forged |
	link := TesseraOpenLinkStub answering: [ nil ].
	loop instVarNamed: 'authority' put: link.
	loop showStorage.
	self assert: link written isNil description: 'nothing to show in a lineage that began empty'.
	storage := (ByteBuffer new: 16 withAll: 7) asByteArray.
	loop showing: storage; showStorage.
	self assert: (TesseraAuthorityWire requestFrom: link written) equals: { #step:. { { #show. { 1. storage }. ByteArray new } } }.
	link write: nil.
	loop showStorage.
	self assert: link written isNil.
	replica := TesseraKeepingReplica spawn.
	loop instVarNamed: 'homes' put: { { nil. replica } }.
	kept := [ { (replica request: #keptCount) observation value. (replica request: #lastKept) observation value } ].
	issuer := TesseraTestDeployment authorityOf: 'rest' leaseMillis: 4000 homes: 1.
	connections trust takeAuthority: issuer credentialBytes issuer: connections trust issuer.
	word := [ :type :inService | issuer statementOfType: type subject: { nil. nil. nil } fence: { 2. 9 } body: { { { 1. 1. 9 } }. inService } ].
	others := TesseraTestDeployment authorityOf: 'another' leaseMillis: 4000 homes: 1.
	{ word value: 13 value: 1. others statementOfType: 4 subject: { nil. nil. nil } fence: { 2. 9 } body: { { { 1. 1. 9 } }. 1 } } do: [ :each |
		loop authorityAnswered: { #step. #show. each } ].
	forged := word value: 4 value: 1.
	loop authorityAnswered: { #step. #show. (forged copyFrom: 1 to: forged size - 1) copyWith: (forged last bitXor: 1) }.
	self assert: kept value first equals: 0.
	loop authorityAnswered: { #step. #show. word value: 4 value: 0 }.
	self assert: kept value equals: { 1. word value: 4 value: 0 }.
	loop instVarNamed: 'showDueAt' put: loop now.
	loop showStorage.
	self assert: link written notNil.
	loop authorityAnswered: { #step. #show. word value: 4 value: 1 }.
	self assert: kept value equals: { 2. word value: 4 value: 1 }.
	link write: nil.
	loop instVarNamed: 'showDueAt' put: loop now.
	loop showStorage; authorityAnswered: { #step. #show. word value: 4 value: 0 }.
	self assert: link written isNil.
	self assert: kept value first equals: 2
]

{ #category : #tests }
TesseraLoopRestTest >> testARestEndsAtTheFirstDeadline [
	"Each of the loop's deadlines ends a rest: the look at the channels, a home's wake, the voter's heartbeat, a channel to be made again, the lease's request. A wake that is over ends it at once."
	| link |
	self assertRest: 1000.
	loop wakeAfter: 700000 token: #(#test) home: nil.
	self assertRest: 700.
	loop raft instVarNamed: 'heartbeatDue' put: loop now + 600.
	self assertRest: 600.
	link := TesseraKeptLink to: 'node-2' utf8Encoded port: 1 role: loop role peerRole: loop role over: connections.
	link instVarNamed: 'retryAt' put: loop now + 550.
	(loop instVarNamed: 'outgoing') at: 2 put: link.
	self assertRest: 550.
	self leaseOf: 1000000.
	self assertRest: 500.
	timer at: 1 put: 460000.
	self assertRest: 40.
	loop wakeAfter: 0 token: #(#test) home: nil.
	self assert: loop restMillis <= 0
]

{ #category : #tests }
TesseraLoopRestTest >> testALoopLooksInEachPassWhileSomethingIsUnderWay [
	"No rest for stirredMillis after a question on the inbox or a message to a home, nor while a message waits for a full mailbox, pieces of a checkpoint wait to go, or a commit was not told on."
	| cell |
	cell := SharedQueue new: 1.
	inbox nextPut: { #leaderHint. #(). cell reference } asReadOnlyCopy.
	loop serveInboxInto: OrderedCollection new.
	self assert: cell isEmpty not.
	self assert: loop restMillis equals: 0.
	self quieten.
	self assert: loop restMillis > 0.
	loop tell: nil selector: #applyThrough: arguments: #(1).
	self assert: loop restMillis equals: 0.
	#('untold' 'going' 'notified') with: { { nil }. (Dictionary new at: 2 put: nil; yourself). -1 } do: [ :name :value | | before |
		self quieten.
		before := loop instVarNamed: name.
		loop instVarNamed: name put: value.
		self assert: loop restMillis = 0 description: name.
		loop instVarNamed: name put: before ].
	self quieten.
	self assert: loop restMillis > 0
]

{ #category : #tests }
TesseraLoopRestTest >> testALeaseThatEndsInARestServesNothing [
	"§6.4.3: a voter writes and reports nothing once its lease has ended, however long its loop rests: the holder's timer is read at each proposal and each message, and no pass is needed to find the end. A microsecond before, the same proposal is appended."
	| propose actions |
	self leaseOf: 1000000.
	self quieten.
	propose := [ | cell |
		cell := SharedQueue new: 1.
		loop propose: { #mutationCompletion. 1. #[1 2 3]. loop raft term } reply: cell reference into: OrderedCollection new.
		{ cell isEmpty. loop raft store lastIndex } ].
	timer at: 1 put: 999999.
	self assert: propose value last equals: 1.
	self assert: loop raft isPaused not.
	timer at: 1 put: 1000000.
	self assert: loop raft isPaused.
	self assert: propose value last equals: 1.
	actions := OrderedCollection new.
	loop raft receive: { #append. loop raft term + 1. 2. 0. 0. #(). 0 } from: 2 at: loop now random: (TesseraSeededRandom seed: 7) into: actions.
	self assert: actions isEmpty.
	self assert: loop raft store lastIndex equals: 1
]

{ #category : #tests }
TesseraLoopRestTest >> testTheLongestRestsLoseNoLeaseAtATightMargin [
	"A holder asks again when its margin remains, half of a scaled lease (TesseraProfile leaseMarginMicrosFor:), Appendix A's being 30 minutes. Here the margin is half of the longest rest, so that a rest that went past the moment to ask could outlast the lease. Every rest is as long as the loop allows, but for those that a connection ends early, by which the rests fall out of step with the lease; the authority answers at once. The lease never ends, since the rest ends when the request is due."
	| holder var rests |
	holder := self leaseOf: 1000 * TesseraNodeLoop quietMillis.
	rests := 0.
	1 to: 500 do: [ :i | | var rest |
		self quieten.
		rest := (loop restMillis min: TesseraNodeLoop quietMillis) max: 1.
		i \\ 3 = 0 ifTrue: [ rest := rest min: i \\ 23 + 1 ].
		rests := rests + rest.
		timer at: 1 put: timer first + (1000 * rest).
		self assert: holder isLive description: 'the lease ended after ' , i printString , ' rests'.
		loop serviceLease ].
	self assert: rests > (10 * TesseraNodeLoop quietMillis)
]

{ #category : #tests }
TesseraLoopRestTest >> testAServerLooksWhileAnAnswerIsAwaited [
	"The answer of a home comes on a cell, which ends no rest: while a delivery waits the server looks in each pass."
	| server |
	server := TesseraNodeServer homes: { { nil. #(1 1 nil) } } group: 1 connections: connections.
	self assert: (server restMillis between: 1 and: 1000).
	(server instVarNamed: 'waiting') add: { nil. [ false ]. nil. 0 }.
	self assert: server restMillis equals: 0
]

{ #category : #tests }
TesseraLoopRestTest >> testALoopAtRestPassesSeldom [
	"In a second and a half on the real clock, of which a loop at rest used to make 300 passes: far fewer now, and it ends when it is told to."
	| passes task theInbox |
	(TesseraNodeLoopTest new sleepsInRealTime) ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor)' ].
	theInbox := inbox reference.
	task := Task execute: [ SystemClock sleepMillis: 1500. (SharedQueue on: theInbox) nextPut: { #stop. #(). nil } asReadOnlyCopy ].
	passes := TesseraNodeLoop run: { loop }.
	task value.
	self assert: passes < 100 description: passes printString , ' passes'
]
