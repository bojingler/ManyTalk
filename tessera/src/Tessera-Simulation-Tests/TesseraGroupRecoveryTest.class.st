"TESSERA §7.3's application and recovery cases for one home on a simulated group of three (TesseraGroupCase, §1.2's stock): a crash at each point of an entry's life on its leader — after the versions are installed and before the completion and the outbox (§2.2's case), between the commit and the apply, between the apply and the reply — leaves the whole committed sale or nothing, the retry finds it, and the crashed replica recovers by replay to the others' state; a voter whose acknowledged entry fails its checksum stops (§2.1), the group goes on with its majority, and the voter rebuilt from its peers catches up to the same state, no result changed; a replica whose applied version of an object differs from the one a committed transition expects is quarantined by the consistency fault (§2.1), and rebuilt — also when the transition only read the object, which its dependency set records with the version read (TESSERA v1.6 §1.3 L582; slice 5q)."
Class {
	#name : #TesseraGroupRecoveryTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraGroupRecoveryTest >> countAt: aNode [
	^ (self queryAt: aNode selector: #count with: #()) result
]

{ #category : #helpers }
TesseraGroupRecoveryTest >> saleCrashingAt: aPoint [
	"The sale of the last item with aPoint armed on the leader; answers a description of what went wrong, or nil."
	| first second retry |
	first := self leader.
	(self submit: (self attempt: #replenish: with: #(1) token: 'deploy' session: alice attempt: 1) at: first) isCommitted ifFalse: [ ^ aPoint , ': the stock was not replenished' ].
	self arm: aPoint at: first.
	(self submit: (self attempt: #sellOneFor: with: #('order-a') token: 'order-a' session: alice attempt: 1) at: first) ifNotNil: [ ^ aPoint , ': a reply came back from the crashed leader' ].
	(self isUp: first) ifTrue: [ ^ aPoint , ': the leader did not crash' ].
	second := self leader.
	retry := self submit: (self attempt: #sellOneFor: with: #('order-a') token: 'order-a' session: alice attempt: 2) at: second.
	(retry notNil and: [ retry isCommitted and: [ retry result = 0 ] ]) ifFalse: [ ^ aPoint , ': the retry did not find the sale' ].
	self fault: { #restart. first } asReadOnlyCopy.
	self runFor: 3000.
	self digests asSet size = 1 ifFalse: [ ^ aPoint , ': the replicas differ after the replay' ].
	(self outboxAt: first) size = 1 ifFalse: [ ^ aPoint , ': the replayed replica does not hold one instruction' ].
	^ nil
]

{ #category : #tests }
TesseraGroupRecoveryTest >> testACorruptedEntryStopsItsVoterUntilItIsRebuiltFromItsPeers [
	"§7.3, L2499, and §2.1: corrupt one acknowledged entry on one voter; it stops voting and serving when it reads it, never skipping or guessing; the group commits with its majority; the voter rebuilt from its peers catches up, and no result changes."
	| first follower sale |
	first := self leader.
	follower := (#(1 2 3) reject: [ :each | each = first ]) first.
	self assert: (self submit: (self attempt: #replenish: with: #(2) token: 'deploy' session: alice attempt: 1) at: first) isCommitted.
	self runFor: 1000.
	self fault: { #corrupt. follower. 3 } asReadOnlyCopy.
	sale := self submit: (self attempt: #sellOneFor: with: #('order-a') token: 'order-a' session: alice attempt: 1) at: first.
	self assert: sale isCommitted.
	self assert: sale result equals: 1.
	self runFor: 1000.
	self assert: (((self ask: #roles) detect: [ :each | each first = follower ]) at: 2) = #stopped description: 'the voter that read the damaged entry stopped'.
	self fault: { #rebuild. follower } asReadOnlyCopy.
	self runFor: 3000.
	self assert: (((self ask: #roles) detect: [ :each | each first = follower ]) at: 2) equals: #follower.
	self assert: self digests asSet size = 1 description: 'the rebuilt voter holds what the others hold'.
	self assert: (self countAt: first) equals: 1
]

{ #category : #tests }
TesseraGroupRecoveryTest >> testACrashAtEachPointOfAnEntryLeavesAllOfItOrNone [
	"§7.3, L2497: interrupt an entry's life at each point on its leader; after the restart every replica holds the whole committed sale — one decrement, its receipt, one instruction — and none half of it (§2.2)."
	| failures |
	failures := OrderedCollection new.
	#(#afterInstall #beforeApply #beforeReply) doWithIndex: [ :each :i |
		i > 1 ifTrue: [ self setUp ].
		(self saleCrashingAt: each) ifNotNil: [ :failure | failures add: failure ] ].
	self assert: failures isEmpty description: failures printString
]

{ #category : #tests }
TesseraGroupRecoveryTest >> testAnUnexpectedVersionQuarantinesTheReplica [
	"§2.1, L925: a follower whose applied version of the stock differs from the one a committed transition expects does not install it, nor convert it into another result: a consistency fault quarantines it; the group commits on with its majority, and the follower rebuilt from its peers holds the others' state."
	| first follower sale |
	first := self leader.
	follower := (#(1 2 3) reject: [ :each | each = first ]) first.
	self assert: (self submit: (self attempt: #replenish: with: #(2) token: 'deploy' session: alice attempt: 1) at: first) isCommitted.
	self runFor: 1000.
	self fault: { #diverge. follower. root oid } asReadOnlyCopy.
	sale := self submit: (self attempt: #sellOneFor: with: #('order-a') token: 'order-a' session: alice attempt: 1) at: first.
	self assert: sale isCommitted.
	self runFor: 1000.
	self assert: ((self homeOf: follower) request: #isQuarantined) observation value description: 'the follower quarantined itself'.
	self deny: ((self homeOf: first) request: #isQuarantined) observation value.
	self fault: { #rebuild. follower } asReadOnlyCopy.
	self runFor: 3000.
	self deny: ((self homeOf: follower) request: #isQuarantined) observation value.
	self assert: self digests asSet size = 1 description: 'the rebuilt replica holds what the others hold'.
	self assert: (self countAt: first) equals: 1
]

{ #category : #tests }
TesseraGroupRecoveryTest >> testAReadOnlyDependencyAtAnotherVersionQuarantinesTheReplica [
	"§1.3 L582, L583, §2.1 L923–925 (TESSERA v1.6; slice 5q): a sale of a sold-out stock only reads it, and is recorded rejected with its dependency set, the stock at the version it read, so a follower whose applied version of the stock differs does not install the transition, though it changes nothing: the consistency fault quarantines it, and the leader goes on. stock-1's requests alone, so that the history format's checker decides the run."
	| first follower look |
	first := self leader.
	follower := (#(1 2 3) reject: [ :each | each = first ]) first.
	self assert: (self submit: (self attempt: #replenish: with: #(1) token: 'deploy' session: alice attempt: 1) at: first) isCommitted.
	self assert: (self submit: (self attempt: #sellOneFor: with: #('o1') token: 'sale' session: alice attempt: 1) at: first) isCommitted.
	self runFor: 1000.
	self fault: { #diverge. follower. root oid } asReadOnlyCopy.
	look := self submit: (self attempt: #sellOneFor: with: #('o2') token: 'sold out' session: alice attempt: 1) at: first.
	self assert: look isRejected.
	self assert: look reason equals: 1.
	self runFor: 1000.
	self assert: ((self homeOf: follower) request: #isQuarantined) observation value description: 'the follower quarantined itself at a transition that changes nothing'.
	self deny: ((self homeOf: first) request: #isQuarantined) observation value
]

{ #category : #tests }
TesseraGroupRecoveryTest >> testAnAcknowledgedSaleOutlivesARebuiltVoterAndALostLeader [
	"§2.1 L904, from the review before the merge with main: the leader and one follower commit a sale while the third voter is down. The follower's log is damaged and rebuilt, the leader ends before the follower has caught up, and the third voter, which never had the sale, comes back. There is no leader then, or one that knows the sale; before, the two elected one that did not, and the answered sale was Unrecorded. With the old leader back the sale stands."
	| first follower third sale look var leading |
	first := self leader.
	follower := (#(1 2 3) reject: [ :each | each = first ]) first.
	third := (#(1 2 3) reject: [ :each | each = first ]) last.
	self assert: (self submit: (self attempt: #replenish: with: #(5) token: 'deploy' session: alice attempt: 1) at: first) isCommitted.
	self runFor: 1000.
	self fault: { #crash. third } asReadOnlyCopy.
	sale := self submit: (self attempt: #sellOneFor: with: #('order-a') token: 'order-a' session: alice attempt: 1) at: first.
	self assert: sale isCommitted.
	self runFor: 1000.
	self fault: { #corrupt. follower. (((self ask: #roles) detect: [ :each | each first = follower ]) at: 4) } asReadOnlyCopy.
	self submit: (self attempt: #sellOneFor: with: #('order-b') token: 'order-b' session: alice attempt: 1) at: first.
	self runFor: 1000.
	self assert: (((self ask: #roles) detect: [ :each | each first = follower ]) at: 2) equals: #stopped.
	self fault: { #crash. first } asReadOnlyCopy.
	self fault: { #rebuild. follower } asReadOnlyCopy.
	self fault: { #restart. third } asReadOnlyCopy.
	self runFor: 5000.
	leading := (self ask: #roles) select: [ :each | (each at: 2) = #leader ].
	self assert: leading isEmpty description: 'nobody can be elected: ' , leading printString.
	self fault: { #restart. first } asReadOnlyCopy.
	self runFor: 8000.
	leading := (self ask: #roles) detect: [ :each | (each at: 2) = #leader ].
	look := self lookUp: (self attempt: #sellOneFor: with: #('order-a') token: 'order-a' session: alice attempt: 2) at: leading first.
	self assert: look isCommitted description: 'the acknowledged sale is now ' , look printString.
	self assert: ((self ask: #log) anySatisfy: [ :each | (each includes: #restored) and: [ (each at: 2) = follower ] ]) description: 'the rebuilt voter votes again'
]

{ #category : #helpers }
TesseraGroupRecoveryTest >> restartAll [
	"Every machine of the group stops and starts again, and the group has a leader."
	#(1 2 3) do: [ :each | self fault: { #crash. each } asReadOnlyCopy ].
	self runFor: 500.
	#(1 2 3) do: [ :each | self fault: { #restart. each } asReadOnlyCopy ].
	self runFor: 3000
]

{ #category : #helpers }
TesseraGroupRecoveryTest >> changeLeader [
	"The leader stops, another is elected, and the first starts again."
	| old |
	old := self leader.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 3000.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 3000.
	self deny: self leader = old
]

{ #category : #tests }
TesseraGroupRecoveryTest >> testAnElectionWritesNothingWhereNothingWaits [
	"A new leader makes itself ready by itself only for what may wait (TesseraHome led). A home that nobody asked anything since it was opened writes nothing, whether its leader changes or all machines start again. One that completed a request writes one entry, the new leader's block, after each start of all its machines, whose voters do not know the completion to be committed any more (§2.1), and nothing at a change of leader, whose successor has applied it."
	| var before blocks |
	before := ((self ask: #roles) collect: [ :each | each at: 5 ]) asArray.
	self restartAll; changeLeader; restartAll; changeLeader.
	self assert: ((self ask: #roles) collect: [ :each | each at: 5 ]) asArray equals: before.
	self assert: (self submit: (self attempt: #replenish: with: #(2) token: 'deploy' session: alice attempt: 1) at: self leader) isCommitted.
	blocks := OrderedCollection with: (self countOf: #allocationBlock).
	#(#changeLeader #changeLeader #restartAll #restartAll #changeLeader #changeLeader #restartAll) do: [ :each |
		before := ((self ask: #roles) inject: 0 into: [ :most :role | most max: (role at: 5) ]).
		self perform: each.
		blocks add: (self countOf: #allocationBlock).
		self assert: ((self ask: #roles) inject: 0 into: [ :most :role | most max: (role at: 5) ]) - before = (blocks last - (blocks at: blocks size - 1)) description: 'nothing but blocks: ' , each ].
	self assert: ((2 to: blocks size) collect: [ :i | (blocks at: i) - (blocks at: i - 1) ]) asArray equals: #(0 0 1 1 0 0 1) asArray.
	self assert: self digests asSet size equals: 1
]
