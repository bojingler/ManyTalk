"TesseraNodeLoopTest's three node loops under fencing mechanism 3 (§6.4.3; TM4's slice 4f4), every test of it run again so: setUp runs the identity authority's loop in a Task of its own (TesseraAuthorityLoop over a journal on a memory disk, leases of leaseMillis), builds the home's configuration from the facts it answers (TesseraNodeMain configurationFromFacts:root:classes:), and runs the node loops in another Task, each with its voter's lease holder (TesseraNodeMain holderFor:facts:) and the authority's port (TesseraNodeLoop lease:authorityPort:); sessions come from the authority's process (sessionFor:). Its own tests: every voter holds a lease; an outage of the authority shorter than the margin stops no commit; and when the leases end while the authority is down, commits stop and resume once it is back (§7.2 L2382, L2386). Real time throughout: skipped on manytalk test's virtual clock."
Class {
	#name : #TesseraLeasedNodeLoopTest,
	#superclass : #TesseraNodeLoopTest,
	#instVars : [ 'authorityInbox', 'portCell', 'authorityTask' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraLeasedNodeLoopTest class >> runAuthorityOn: anInbox port: aCell leaseMillis: aMillis [
	"Run the authority's loop in this process over a journal on a memory disk, listening on a port the system chooses, which goes on aCell, until it is stopped."
	| loop |
	loop := TesseraAuthorityLoop
		authority: (TesseraAuthorityMain authorityOn: TesseraMemoryDisk empty deployment: 'tessera-node' utf8Encoded voters: 3 leaseMillis: aMillis)
		home: 1
		inbox: anInbox.
	aCell at: 1 put: (loop listenOn: 0).
	^ TesseraNodeLoop run: { loop }
]

{ #category : #running }
TesseraLeasedNodeLoopTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup facts: someFacts authorityPort: aPort [
	"Run one loop per address in this process (loopsAt:homes:group:), each holding its voter's lease from the authority on aPort, until each is stopped."
	| loops |
	loops := self loopsAt: someAddresses homes: someHomes group: aGroup.
	loops do: [ :each | each lease: (TesseraNodeMain holderFor: each id facts: someFacts) authorityPort: aPort ].
	^ TesseraNodeLoop run: loops
]

{ #category : #helpers }
TesseraLeasedNodeLoopTest >> askAuthority: aSelector [
	"The authority loop's answer to a question, or nil when none comes within five seconds."
	| cell |
	cell := SharedQueue new: 1.
	(SharedQueue on: authorityInbox) nextPut: { aSelector. #(). cell reference } asReadOnlyCopy.
	(self waitUntil: [ cell isEmpty not ] millis: 5000) ifFalse: [ ^ nil ].
	^ cell next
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
	"A new session of aCallerName, issued by the authority's process over the wire."
	| client |
	client := TesseraAuthorityClient connectToPort: (portCell at: 1) within: 2000.
	^ [ TesseraSession caller: aCallerName utf8Encoded statement: (client sessionFor: aCallerName) ] ensure: [ client close ]
]

{ #category : #running }
TesseraLeasedNodeLoopTest >> setUp [
	| theInbox theCell runner theLease thePort client facts theAddresses theHomes theGroup |
	self sleepsInRealTime ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): the authority''s and the nodes'' loops run in real time in the image and under --parallel' ].
	theInbox := TesseraNodeAddress newInbox.
	theCell := SharedStorage size: 1 initial: 0.
	runner := self class.
	theLease := self leaseMillis.
	authorityInbox := theInbox.
	portCell := theCell.
	authorityTask := Task execute: [ runner runAuthorityOn: theInbox port: theCell leaseMillis: theLease ].
	self assert: (self waitUntil: [ (theCell at: 1) > 0 ] millis: 5000) description: 'the authority listens'.
	thePort := theCell at: 1.
	client := TesseraAuthorityClient connectToPort: thePort within: 2000.
	facts := client facts.
	client close.
	configuration := self shrink: ((TesseraNodeMain configurationFromFacts: facts root: #TesseraStock classes: #(#TesseraStock)) withTicksOf: 640000 rateBound: 101 / 100).
	theAddresses := ((1 to: 3) collect: [ :i | TesseraNodeAddress node: i inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife ]) asArray asReadOnlyCopy.
	theHomes := (theAddresses collect: [ :each | TesseraHome spawnWith: configuration log: each ]) asArray asReadOnlyCopy.
	theGroup := configuration group.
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
	self askAuthority: #stop.
	authorityInbox := nil
]

{ #category : #tests }
TesseraLeasedNodeLoopTest >> testAShortOutageOfTheAuthorityStopsNothing [
	"§7.2 L2382: the authority down for less than the margin; the leases held go on, every commit is made meanwhile, and they are renewed once it is back."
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
	"§7.2 L2386, §6.4.3: the authority down for longer than a lease; once every lease has ended no voter writes or reports, so nothing commits; once the authority is back the voters lease again, one leads, and commits resume."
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
	"aConfiguration as the test wants it: for the further range's case, blocks of 2^18 OIDs and 2^14 effect IDs, a quarter of the authority's ranges, so that the leader holds fewer than four blocks unused once it holds its first, and asks for the next range at once (TM4's slice 4f5); as it is for every other."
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
