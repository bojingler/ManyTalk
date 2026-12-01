"TESSERA §7.2's stale-read cases for one home on a simulated group of three (TesseraGroupCase; §2.3, 'Stale reads'; decision T25), §1.2's stock: a follower cut off from the leader has not applied a committed request; a stale read there without a minimum position answers the older state and names its revision, one passing the receipt's revision is answered NoCachedValue at once, and once the follower has caught up it is answered at that revision or above; alternating stale reads between replicas, each passing the highest revision answered so far, never name a lower one; a stale read proposes no entry; one that would store is refused MutationRequiresRequest."
Class {
	#name : #TesseraGroupStaleReadTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraGroupStaleReadTest >> readStale: aSelector with: someArguments at: aNode minimum: aPositionOrNil [
	"A stale read of the root's aSelector at aNode, run for a while; its response, or nil."
	| query |
	query := TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: root oid) operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments declared: #()).
	^ self request: { query. aPositionOrNil } asReadOnlyCopy operation: #readStale: at: aNode
]

{ #category : #helpers }
TesseraGroupStaleReadTest >> positionAt: aRevision [
	"A minimum position in the first lineage and timeline 1."
	^ { 1. 1. aRevision } asReadOnlyCopy
]

{ #category : #tests }
TesseraGroupStaleReadTest >> testALaggingFollowerAnswersOnlyAtItsMinimumPosition [
	"§7.2, stale reads, 'The minimum position': commit a request while a follower is cut off; a stale read there without a minimum position answers the state before it, naming that revision; one passing the receipt's revision is answered NoCachedValue at once; after the partition heals and the follower applies the entry, it answers at that revision or above, with the new state."
	| leader follower others committed before old refused caught entries |
	leader := self leader.
	follower := (#(1 2 3) reject: [ :each | each = leader ]) first.
	others := (#(1 2 3) reject: [ :each | each = follower ]) asArray.
	self assert: (self submit: (self attempt: #replenish: with: #(1) token: 'deploy' session: alice attempt: 1) at: leader) isCommitted.
	self runFor: 1000.
	before := self readStale: #count with: #() at: follower minimum: nil.
	self assert: before kind equals: #stale.
	self assert: before result equals: 1.
	self fault: { #partition. { { follower } asReadOnlyCopy. others asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	committed := self submit: (self attempt: #replenish: with: #(2) token: 'more' session: alice attempt: 1) at: leader.
	self assert: committed isCommitted.
	entries := self countOf: #strictObservation.
	old := self readStale: #count with: #() at: follower minimum: nil.
	self assert: old kind equals: #stale.
	self assert: old result = 1 description: 'the state before the request it has not applied'.
	self assert: old revision < committed revision.
	refused := self readStale: #count with: #() at: follower minimum: (self positionAt: committed revision).
	self assert: refused kind equals: #noCachedValue.
	self fault: { #heal } asReadOnlyCopy.
	self runFor: 3000.
	caught := self readStale: #count with: #() at: follower minimum: (self positionAt: committed revision).
	self assert: caught kind equals: #stale.
	self assert: caught revision >= committed revision.
	self assert: caught result equals: 3.
	self assert: (self countOf: #strictObservation) = entries description: 'a stale read proposes no entry'
]

{ #category : #tests }
TesseraGroupStaleReadTest >> testAlternatingStaleReadsNeverReadAnOlderState [
	"§7.2, stale reads, monotonic reads: stale reads alternate between the replicas, each passing the highest revision answered so far; none names a lower one (NoCachedValue where a replica is behind it)."
	| leader var highest |
	leader := self leader.
	1 to: 3 do: [ :i | self submit: (self attempt: #replenish: with: #(1) token: 'r' , i printString session: alice attempt: 1) at: leader ].
	highest := 0.
	#(1 2 3 1 2 3) do: [ :node | | answer |
		answer := self readStale: #count with: #() at: node minimum: (self positionAt: highest).
		self assert: (#(#stale #noCachedValue) includes: answer kind).
		answer kind = #stale ifTrue: [
			self assert: answer revision >= highest.
			highest := answer revision ] ]
]

{ #category : #tests }
TesseraGroupStaleReadTest >> testAStaleReadThatWouldStoreIsRefused [
	"§2.3: a stale read is a read-only query; one that stores into a published object is refused MutationRequiresRequest, as a strict query is (R5.6), and nothing is logged."
	| entries answer |
	entries := (self ask: #committedLog) size.
	answer := self readStale: #replenish: with: #(1) at: self leader minimum: nil.
	self assert: answer kind equals: #mutationRequiresRequest.
	self assert: (self ask: #committedLog) size equals: entries
]
