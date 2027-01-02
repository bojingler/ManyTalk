"TesseraNodeLoopTest's three node loops under fencing mechanism 3 (§6.4.3; TM4's slice 4f4), every test of it run again so: setUp runs the identity authority's loop in a Task of its own (TesseraTestDeployment runAuthorityOf:…, leases of leaseMillis), builds the home's configuration from the facts it answers (TesseraNodeMain configurationFromFacts:index:root:classes:trust:), and runs the node loops in another Task, each with its voter's lease holder (TesseraNodeMain holderFor:facts:suite:) and the authority's machine and port (TesseraNodeLoop lease:authority:port:); each caller asks the authority's process for its own session (sessionFor:). Its own tests: every voter holds a lease; an outage of the authority shorter than the margin stops no commit; and when the leases end while the authority is down, commits stop and resume once it is back (§7.2 L2398, L2402). Real time throughout: skipped on manytalk test's virtual clock."
Class {
	#name : #TesseraLeasedNodeLoopTest,
	#superclass : #TesseraNodeLoopTest,
	#instVars : [ 'authorityInbox', 'portCell', 'authorityTask' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraLeasedNodeLoopTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup facts: someFacts authorityPort: aPort [
	"Run one loop per address in this process (loopsAt:homes:group:), each holding its voter's lease from the authority on aPort, until each is stopped."
	| loops |
	loops := self loopsAt: someAddresses homes: someHomes group: aGroup.
	^ TesseraTestDeployment run: loops after: [ loops do: [ :each |
		each
			lease: (TesseraNodeMain holderFor: each id facts: someFacts suite: TesseraTestDeployment suite)
			authority: TesseraTestDeployment authorityMachine
			port: aPort ] ]
]

{ #category : #helpers }
TesseraLeasedNodeLoopTest >> askAuthority: aSelector [
	"The authority loop's answer to a question, or nil when none comes within the patience."
	^ self askAuthority: aSelector within: self patience
]

{ #category : #helpers }
TesseraLeasedNodeLoopTest >> askAuthority: aSelector within: milliseconds [
	"The authority loop's answer to a question, or nil when none comes in time; an error where its Task ended on one."
	^ TesseraTestDeployment answerTo: aSelector with: #() at: authorityInbox of: authorityTask within: milliseconds
]

{ #category : #running }
TesseraLeasedNodeLoopTest >> leaseMillis [
	"4 s leases: a margin of 2 s, Δ_guard just above 4 s."
	^ 4000
]

{ #category : #helpers }
TesseraLeasedNodeLoopTest >> leases [
	"Each node's lease as its loop's status shows it, { live. milliseconds remaining. validations }, or nil for a loop that did not answer."
	^ self statuses collect: [ :each | each isNil ifTrue: [ nil ] ifFalse: [ each at: 9 ] ]
]

{ #category : #helpers }
TesseraLeasedNodeLoopTest >> openOnLeader [
	"The leader's node, once one leads and its home is open."
	| var leader |
	leader := nil.
	self assert: (self waitUntil: [ (leader := self leader) notNil ] millis: self patience) description: 'one leader'.
	((homes at: leader) request: #open) observation value.
	^ leader
]

{ #category : #helpers }
TesseraLeasedNodeLoopTest >> sessionFor: aCallerName [
	"A new session of aCallerName, issued to it by the authority's process over the wire."
	| client |
	client := self clientAs: aCallerName.
	^ [ TesseraSession caller: aCallerName utf8Encoded statement: (client sessionFor: aCallerName) ] ensure: [ client close ]
]

{ #category : #running }
TesseraLeasedNodeLoopTest >> setUp [
	| theInbox theCell thePort runner client facts trust theAddresses theHomes theGroup |
	self sleepsInRealTime ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): the authority''s and the nodes'' loops run in real time in the image and under --parallel' ].
	theInbox := TesseraNodeAddress newInbox.
	theCell := SharedStorage size: 1 initial: 0.
	authorityInbox := theInbox.
	portCell := theCell.
	authorityTask := self startAuthority: theInbox cell: theCell.
	self assert: (self waitUntil: [ (theCell at: 1) > 0 ] millis: self patience) description: 'the authority listens'.
	thePort := theCell at: 1.
	client := self clientAs: 'alice'.
	facts := client facts.
	client close.
	trust := TesseraTestDeployment trustOf: 'node-1' deployment: 'tessera-node'.
	configuration := self boundForTheTest: (self shrink: ((TesseraNodeMain configurationFromFacts: facts index: 1 root: #TesseraStock classes: #(#TesseraStock) trust: trust) withTicksOf: 640000 rateBound: 101 / 100)).
	theAddresses := ((1 to: 3) collect: [ :i | TesseraNodeAddress node: i inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife ]) asArray asReadOnlyCopy.
	theHomes := (theAddresses collect: [ :each | TesseraHome spawnWith: configuration log: each ]) asArray asReadOnlyCopy.
	theGroup := configuration group.
	runner := self class.
	addresses := theAddresses.
	homes := theHomes.
	task := Task execute: [ runner runLoopsAt: theAddresses homes: theHomes group: theGroup facts: facts authorityPort: thePort ]
]

{ #category : #helpers }
TesseraLeasedNodeLoopTest >> submit: aSelector with: someArguments token: aToken as: aSession to: aNode [
	"The response of node aNode's home to a keyed request to the root."
	| root target |
	root := ((homes at: aNode) request: #rootReference) observation value.
	target := RemoteStandIn for: TesseraStock oid: root oid timeline: 1.
	^ ((homes at: aNode) request: #submit: with: (Tessera attemptOn: target requestId: (aSession requestId: aToken) send: aSelector withArguments: someArguments attempt: 1)) observation value
]

{ #category : #running }
TesseraLeasedNodeLoopTest >> tearDown [
	"The node loops stopped (TesseraNodeLoopTest tearDown), then the authority's, once."
	super tearDown.
	authorityInbox isNil ifTrue: [ ^ self ].
	authorityTask observation isPending ifTrue: [ self askAuthority: #stop within: TesseraTestDeployment stoppingMillis ].
	authorityInbox := nil
]

{ #category : #tests }
TesseraLeasedNodeLoopTest >> testAShortOutageOfTheAuthorityStopsNothing [
	"§7.2 L2398: the authority down for less than the margin; the leases held go on, every commit is made meanwhile, and they are renewed once it is back."
	| leader alice |
	leader := self openOnLeader.
	alice := self sessionFor: 'alice'.
	self assert: (self submit: #replenish: with: #(1) token: 'before' as: alice to: leader) isCommitted.
	self assert: (self askAuthority: #crash) equals: true.
	self assert: (self submit: #replenish: with: #(1) token: 'during' as: alice to: leader) isCommitted description: 'a commit while the authority is down'.
	SystemClock sleepMillis: 500.
	self assert: (self askAuthority: #restart) notNil.
	SystemClock sleepMillis: self leaseMillis + 500.
	self assert: (self leases allSatisfy: [ :each | each notNil and: [ each first ] ]) description: 'the leases were renewed after the authority came back'.
	self assert: (self submit: #replenish: with: #(1) token: 'after' as: alice to: self leader) isCommitted
]

{ #category : #tests }
TesseraLeasedNodeLoopTest >> testCommitsStopWhileNoVoterHoldsALeaseAndResume [
	"§7.2 L2402, §6.4.3: the authority down for longer than a lease; once every lease has ended no voter writes or reports, so nothing commits; once the authority is back the voters lease again, one leads, and commits resume."
	| leader alice response var resumed |
	leader := self openOnLeader.
	alice := self sessionFor: 'alice'.
	self assert: (self submit: #replenish: with: #(1) token: 'before' as: alice to: leader) isCommitted.
	self assert: (self askAuthority: #crash) equals: true.
	self assert: (self waitUntil: [ self leases allSatisfy: [ :each | each notNil and: [ each first not ] ] ] millis: self leaseMillis * 2) description: 'every lease ends while the authority is down'.
	response := self submit: #replenish: with: #(1) token: 'without' as: alice to: leader.
	self deny: response isCommitted description: 'nothing commits without a live lease'.
	self assert: (self askAuthority: #restart) notNil.
	resumed := nil.
	self assert: (self waitUntil: [ | now |
			now := self leader.
			now notNil and: [ (resumed := self submit: #replenish: with: #(1) token: 'after' as: alice to: now) isCommitted ] ] millis: self patience) description: 'commits resume once the authority is back'
]

{ #category : #helpers }
TesseraLeasedNodeLoopTest >> descriptionOf: aHome [
	"The description of a backup of the group with one home, as a node makes it (TM9's slice 9g2)."
	| digest |
	digest := TesseraSha384 digestOf: 'a copy' utf8Encoded.
	^ TesseraBackupRecord
		suite: TesseraTestDeployment suite suiteNumber
		profile: TesseraProfile channelProfile
		deployment: 'tessera-node' utf8Encoded
		lineage: 1
		group: 1
		base: { 0. 0 }
		position: { 5. 1 }
		homes: { { aHome. 1. 5. 5. digest } }
		entriesDigest: digest
]

{ #category : #tests }
TesseraLeasedNodeLoopTest >> testTheAuthoritysProcessRegistersABackup [
	"On the channel on which the voter asks for its leases (§6.5.5, 'Artifacts that outlive their group'; TM9's slice 9g2): what the node's machine says of a backup is signed under its credential of now, a repeat is answered as the first, a refusal comes back in words, the leases go on, and with the authority down the answer is that it cannot be reached, as soon as the channel to it has ended and not once the time for an answer is over."
	| mine others word answers began |
	self assert: (self waitUntil: [ self leases allSatisfy: [ :each | each notNil and: [ each first ] ] ] millis: self patience) description: 'every voter holds a lease'.
	mine := self descriptionOf: configuration home.
	others := self descriptionOf: 99.
	word := self ask: #wordOnBackup with: { mine bytes } at: 2.
	self assert: (TesseraStatement fromSigned: word first) body equals: mine digest.
	self assert: (TesseraCredential fromSigned: word last) machineId equals: 'node-2' utf8Encoded.
	answers := (1 to: 2) collect: [ :i | self ask: #registerBackup with: { mine bytes } at: 2 ].
	self assert: answers asArray equals: #(#registered #registered) asArray.
	self assert: (self ask: #registerBackup with: { others bytes } at: 3) equals: 'no home 99 in timeline 1'.
	self assert: (self ask: #registerBackup with: { mine bytes } at: 3) equals: #registered.
	SystemClock sleepMillis: self leaseMillis.
	self assert: (self leases allSatisfy: [ :each | each notNil and: [ each first ] ]) description: 'the leases were renewed'.
	self assert: (self askAuthority: #crash) equals: true.
	began := SystemClock monotonicMillis.
	self assert: (self waitUntil: [ (self ask: #registerBackup with: { mine bytes } at: 2) == #unreachable ] millis: self patience) description: 'the authority is down'.
	self assert: SystemClock monotonicMillis - began < TesseraNodeLoop registeringMillis description: 'nobody waits for an answer that cannot come'
]

{ #category : #tests }
TesseraLeasedNodeLoopTest >> testEveryVoterHoldsALease [
	| var leases |
	leases := #().
	self assert: (self waitUntil: [ leases := self leases. leases allSatisfy: [ :each | each notNil and: [ each first ] ] ] millis: self patience) description: 'every voter holds a live lease'.
	self assert: (leases allSatisfy: [ :each | (each at: 2) > 0 and: [ (each at: 2) <= self leaseMillis ] ]).
	self assert: (self waitUntil: [ self leases allSatisfy: [ :each | each notNil and: [ (each at: 3) > 0 ] ] ] millis: self patience) description: 'every voter validates under its lease'
]

{ #category : #running }
TesseraLeasedNodeLoopTest >> shrink: aConfiguration [
	"aConfiguration as the test wants it: for the further range's case, blocks of 2^18 OIDs and 2^14 effect IDs, a quarter of the authority's ranges, so that the leader holds fewer than four blocks unused once it holds its first, and asks for the next range at once (TM4's slice 4f5); for the retirement's case, T_retire of 3.2 s and an inclusion lag bound of 1.28 s, a unit test's scale far below Appendix A's (TM4's slice 4g); as it is for every other."
	self selector = #testAKeyRetiresOnRealLoops ifTrue: [ ^ aConfiguration withRetirementAfter: 3200000 inclusionLag: 1280000 ].
	self selector = #testAHomeAsksTheAuthoritysProcessForAFurtherRange ifFalse: [ ^ aConfiguration ].
	^ aConfiguration withBlocksOf: 262144 effects: 16384 reserving: 1 and: 1
]

{ #category : #tests }
TesseraLeasedNodeLoopTest >> testAHomeAsksTheAuthoritysProcessForAFurtherRange [
	"TM4's slice 4f5 over connections: with blocks of a quarter of a range (shrink:), the leader holds fewer than four blocks unused once it holds its first, and asks for range 2 at once; its node's loop carries the request to the authority's loop and the answer back, and the leader commits RSV 2 of OIDs, the range after the first."
	| var leader var reservations rsv |
	leader := nil.
	self assert: (self waitUntil: [ (leader := self leader) notNil ] millis: self patience) description: 'one leader'.
	((homes at: leader) request: #open) observation value.
	reservations := #().
	self assert: (self waitUntil: [
			reservations := (((self ask: #entriesFrom with: #(1) at: leader) ifNil: [ #() ]) select: [ :each | each type = #rangeReservation ])
				collect: [ :each | TesseraTce decode: each payload ].
			reservations anySatisfy: [ :each | (each at: 3) = 1 ] ]
		millis: self patience) description: 'the leader commits a further range of OIDs'.
	rsv := reservations detect: [ :each | (each at: 3) = 1 ].
	self assert: (rsv copyFrom: 4 to: 7) asArray equals: { 1. 2. 1048577. 2097152 }
]

{ #category : #tests }
TesseraLeasedNodeLoopTest >> testAKeyRetiresOnRealLoops [
	"TM4's slice 4g on real loops (§1.5 'Retirement', §1.4 rule 2): after a key's completion the leader cuts a checkpoint within half the inclusion lag bound, every voter keeps its copy, the leader's voter learns the copies from its peers' answers and commits the inclusion record (INC), and once T_retire is credited since then the leader retires the key (RET); a retry under the key is then answered retiredRequest with its disposition, and does not run again."
	| leader session first var types included var answer retired root query read |
	leader := self openOnLeader.
	session := self sessionFor: 'alice'.
	first := self submit: #replenish: with: #(2) token: 'retire-1' as: session to: leader.
	self assert: first isCommitted description: 'the request commits'.
	types := #().
	included := self waitUntil: [ | entries |
			entries := self ask: #entriesFrom with: #(1) at: leader.
			(entries isKindOf: Array) ifTrue: [
				types := (entries collect: [ :each |
					each type = #checkpointControl
						ifTrue: [ (TesseraTce decode: each payload) first ]
						ifFalse: [ each type ] ]) asArray ].
			entries = #compacted or: [ types includes: 73 ] ]
		millis: self patience.
	included ifFalse: [ self assert: false description: 'the leader commits an inclusion record: ' , types printString , '; ' , self loopsReport ].
	answer := nil.
	retired := self waitUntil: [
			answer := self submit: #replenish: with: #(2) token: 'retire-1' as: session to: leader.
			answer kind = #retiredRequest ]
		millis: self patience.
	retired ifFalse: [ self assert: false description: 'the retry is answered retiredRequest: ' , answer printString , '; ' , self loopsReport ].
	self assert: answer disposition = #WasCommitted description: 'with the completion''s disposition'.
	root := ((homes at: leader) request: #rootReference) observation value.
	query := TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: root oid) operation: (TesseraRecords sendOperation: #count) arguments: #() declared: #()).
	read := ((homes at: leader) request: #query: with: query) observation value.
	self assert: (read kind = #read and: [ read result = 2 ]) description: 'the request ran once: ' , read printString
]

{ #category : #helpers }
TesseraLeasedNodeLoopTest >> loopsReport [
	"For a failure's text: each loop's life (2 once it has stopped) and, when all have stopped, how the loops' task ended."
	| lives |
	lives := (addresses collect: [ :each | each life at: 1 ]) asArray.
	(lives allSatisfy: [ :each | each = 2 ]) ifFalse: [ ^ 'lives ' , lives printString ].
	^ 'lives ' , lives printString , ', the loops'' task: ' , ([ task value printString ] on: Error do: [ :e | e class name , ': ' , e messageText printString ])
]

{ #category : #tests }
TesseraLeasedNodeLoopTest >> testALeaderAsksTheAuthoritysProcessForCertificationWhenReady [
	"TM6's slice 6c over connections (§1.5 L882): the leader asks once when it is ready; its node's loop carries the request to the authority's process as record 4 with the home and a token, and the answer, routed back by the home it names, settles the request (nothing awaited after it)."
	| leader var report |
	leader := self openOnLeader.
	report := nil.
	self assert: (self waitUntil: [
			report := ((homes at: leader) request: #certificationReport) observation value.
			report first >= 1 and: [ (report at: 4) isNil ] ]
		millis: self patience) description: 'the request at readiness is asked and answered'
]

{ #category : #helpers }
TesseraLeasedNodeLoopTest >> clientAs: aMachine [
	"A client of the authority's loop, aMachine speaking in its role."
	^ TesseraTestDeployment clientAs: aMachine deployment: 'tessera-node' port: (portCell at: 1)
]

{ #category : #running }
TesseraLeasedNodeLoopTest >> startAuthority: anInbox cell: aCell [
	"The authority's loop in a Task of its own, its port on aCell once it listens."
	| lease |
	lease := self leaseMillis.
	^ Task execute: [ TesseraTestDeployment runAuthorityOf: 'tessera-node' leaseMillis: lease homes: 1 inbox: anInbox port: aCell ]
]
