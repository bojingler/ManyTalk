"The rows of nested closed children (spec §16.7.11, §16.7.12, §16.7.15, §16.7.16, §4.22.11, §19.11.9,
§20.14, §27.6.6; ADR-020 B.2, D.4, E.3, E.4, G, H.6): a structured operation, or an atomicNested:
layer, inside a callback of a transactional collection.

- F-34.3-380: §4.22.11's recursive construction inside atomic:, three levels deep.
- F-34.3-381: one counter through two levels, unscripted and with later members and grandchildren run
  ahead (order nestedCountersMembersAhead).
- F-34.3-382, F-34.3-383: a grandchild's failure handled by its member, and one that escapes it.
- F-34.3-384: the derived cancellation of a member and its grandchildren (order
  nestedCancellationOfACandidate, and unscripted).
- F-34.3-385: a failure through layers and collections nested in each other, handled at each level.
- F-34.3-386, F-34.3-388: §16.7.16's example and its contrasting valid failure, the second with the
  failure's supporting read invalidated before the commit (order nestedFailureInvalidated).
- F-34.3-389: a nested derived cancellation gone with the failure that supported it, by a retry of the
  transaction and by a re-execution of the member alone (orders nestedCancellationRetried and
  nestedCancellationReexecuted).

ManyTalk runs a nested operation only in a member whose predecessors are established: a candidate
that reaches one waits there for its turn (ADR-020 H.6; §16.7.15 permits it: 'It may hold a candidate
at a nested operation until the candidate's own assumptions are discharged'). F-34.3-387, a nested
failure established conditionally inside a candidate, belongs to a variant that ManyTalk does not use
(StagedConformance leftOut); testACandidateWaitsAtItsNestedCollection (order
nestedExampleCandidateWaits) shows the wait and the outcome of the example, without the ID. For the
same reason F-34.3-384's grandchildren have not begun when their member is cancelled; the test holds
for an implementation that runs them.

The callbacks are class-side methods that name their processes for their logical positions, a
grandchild 'C1.0' for position 0 of C1's operation."
Class {
	#name : #ConformanceNestedChildrenTest,
	#superclass : #ConformanceClosedChildCase,
	#category : 'Conformance-ClosedChildren'
}

{ #category : #construction }
ConformanceNestedChildrenTest class >> treePlan [
	"A plan three levels deep below its root, { payload. childPlans }, a literal and so read-only; the
	payloads number the nodes in preorder."
	^ #(1 #(
		#(2 #(
			#(3 #(#(4 #()) #(5 #())))
			#(6 #(#(7 #())))))
		#(8 #(
			#(9 #(#(10 #())))))
		#(11 #())))
]

{ #category : #construction }
ConformanceNestedChildrenTest class >> build: plan in: aSharedRegion registering: aDirectory parallel: aBoolean [
	"§4.22.11's construction: the node of plan, an Array { payload. children } of aSharedRegion, its
	children built by parallelCollect: when aBoolean, else by collect:. Each builder selects the
	region itself and registers its node in aDirectory at its payload, where another process finds
	it as soon as it is published."
	^ aSharedRegion allocateDuring: [
		| node |
		node := Array new: 2.
		node at: 1 put: (plan at: 1).
		node at: 2 put: (aBoolean
			ifTrue: [ (plan at: 2) parallelCollect: [ :each |
				ConformanceNestedChildrenTest build: each in: aSharedRegion registering: aDirectory parallel: true ] ]
			ifFalse: [ (plan at: 2) collect: [ :each |
				ConformanceNestedChildrenTest build: each in: aSharedRegion registering: aDirectory parallel: false ] ]).
		aDirectory at: (plan at: 1) put: node.
		node ]
]

{ #category : #construction }
ConformanceNestedChildrenTest class >> shapeOf: aNode [
	"aNode's tree as nested pairs { payload. childShapes }."
	^ Array with: (aNode at: 1) with: ((aNode at: 2) collect: [ :each | self shapeOf: each ]) asArray
]

{ #category : #construction }
ConformanceNestedChildrenTest class >> buildIn: aRole region: aSharedRegion directory: aDirectory [
	"F-34.3-380's task: the parallel construction inside Transaction atomic:."
	ConformanceClosedChildCase named: aRole.
	Transaction atomic: [ self build: self treePlan in: aSharedRegion registering: aDirectory parallel: true ].
	^ #done
]

{ #category : #counters }
ConformanceNestedChildrenTest class >> next: aCounter [
	"Increment aCounter and answer the value read."
	| value |
	value := aCounter at: 1.
	aCounter at: 1 put: value + 1.
	^ value
]

{ #category : #counters }
ConformanceNestedChildrenTest class >> countAt: anInteger on: aCounter [
	"F-34.3-381's callback: the values aCounter had for the member before its own collection, for its
	three grandchildren, and for the member after it."
	| before nested |
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [ Checkpoint reach: #c0Named381 ].
	before := self next: aCounter.
	nested := #(0 1 2) parallelCollect: [ :j |
		ConformanceClosedChildCase named: 'C' , anInteger printString , '.' , j printString.
		j = 0 ifTrue: [ Checkpoint reach: #grandchild0Named381 ].
		ConformanceNestedChildrenTest next: aCounter ].
	^ (Array with: before) , nested asArray , (Array with: (self next: aCounter))
]

{ #category : #counters }
ConformanceNestedChildrenTest class >> countIn: aRole on: aCounter log: aLog [
	"F-34.3-381's transaction, its answers logged in the family's order."
	| answers |
	ConformanceClosedChildCase named: aRole.
	answers := Transaction atomic: [
		#(0 1 2) parallelCollect: [ :i | ConformanceNestedChildrenTest countAt: i on: aCounter ] ].
	answers do: [ :each | each do: [ :value | ConformanceClosedChildCase logEntry: value in: aLog ] ].
	^ #done
]

{ #category : #failures }
ConformanceNestedChildrenTest class >> member: anInteger failing: aPosition handling: aBoolean members: members grandchildren: grandchildren [
	"F-34.3-382's and F-34.3-383's callback at input position anInteger: it writes its cell of members
	and runs three grandchildren that write theirs of grandchildren. The member at aPosition has its
	last grandchild fail after the write — the last, so that no derived cancellation blurs which
	writes the failure discards — and handles that when aBoolean, writing #handler. Then no member
	ends early, and one that does notes it."
	ConformanceClosedChildCase memberAt: anInteger - 1.
	^ [ members at: anInteger put: #member.
	    [ #(1 2 3) parallelCollect: [ :j |
			grandchildren at: anInteger - 1 * 3 + j put: #grandchild.
			(anInteger = aPosition and: [ j = 3 ]) ifTrue: [
				(ConformanceChildFailure payload: 7) signal: 'the grandchild fails' ].
			j ].
	      #allSucceeded ]
			on: CollectionFailure
			do: [ :failure |
				aBoolean ifFalse: [ failure pass ].
				members at: anInteger put: #handler.
				failure return: #handled ] ]
		ifCurtailed: [ aBoolean ifTrue: [ ConformanceClosedChildCase note: #curtailed ] ]
]

{ #category : #failures }
ConformanceNestedChildrenTest class >> cancelledAt: anInteger cells: cells [
	"F-34.3-384's callback: C0 fails; C1 writes, and runs three grandchildren that write and work on
	until a cancellation reaches them, noting their begin and their end."
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [
		Checkpoint reach: #c0Named384.
		(ConformanceChildFailure payload: 0) signal: 'C0 fails' ].
	cells at: 1 put: #member.
	#(2 3 4) parallelDo: [ :k |
		[ ConformanceClosedChildCase note: #begun384.
		  cells at: k put: #grandchild.
		  ConformanceClosedChildCase spinUntilCancelled ]
			ensure: [ ConformanceClosedChildCase note: #settled384 ] ].
	^ anInteger
]

{ #category : #failures }
ConformanceNestedChildrenTest class >> cancelIn: aRole cells: cells log: aLog [
	"F-34.3-384's transaction: its handler notes the delivery of the aggregate and answers the failed
	positions and whether the cancellation was retained."
	| outcome |
	ConformanceClosedChildCase named: aRole.
	outcome := Transaction atomic: [
		[ #(0 1) parallelCollect: [ :i | ConformanceNestedChildrenTest cancelledAt: i cells: cells ].
		  #(#noFailure) ]
			on: CollectionFailure
			do: [ :failure |
				ConformanceClosedChildCase note: #delivered384.
				failure return: failure positions asArray , (Array with: failure cancellation notNil) ] ].
	outcome do: [ :each | ConformanceClosedChildCase logEntry: each in: aLog ].
	^ #done
]

{ #category : #levels }
ConformanceNestedChildrenTest class >> level: aLevel handlingAt: aHandler cells: cells [
	"F-34.3-385: the construct aLevel, inside a handler when aLevel is aHandler, which records its
	level in cell 8."
	aLevel = aHandler ifFalse: [ ^ self construct: aLevel handlingAt: aHandler cells: cells ].
	^ [ self construct: aLevel handlingAt: aHandler cells: cells ]
		on: Error
		do: [ :error |
			cells at: 8 put: aHandler.
			error return: aHandler ]
]

{ #category : #levels }
ConformanceNestedChildrenTest class >> construct: aLevel handlingAt: aHandler cells: cells [
	"Level 1 is atomic:, 3 and 5 are atomicNested:, 2 and 4 are collections whose first callback
	writes cell 6 or 7 and whose second goes on inwards."
	aLevel = 1 ifTrue: [ ^ Transaction atomic: [ self bodyOf: 1 handlingAt: aHandler cells: cells ] ].
	aLevel odd ifTrue: [ ^ Transaction atomicNested: [ self bodyOf: aLevel handlingAt: aHandler cells: cells ] ].
	^ (#(1 2) parallelCollect: [ :i |
		i = 1
			ifTrue: [ cells at: 5 + (aLevel // 2) put: #sibling. nil ]
			ifFalse: [ ConformanceNestedChildrenTest bodyOf: aLevel handlingAt: aHandler cells: cells ] ]) last
]

{ #category : #levels }
ConformanceNestedChildrenTest class >> bodyOf: aLevel handlingAt: aHandler cells: cells [
	"Write the level's cell, then run the next level, or fail in the innermost."
	cells at: aLevel put: #written.
	aLevel = 5 ifTrue: [ ^ Error signal: 'the innermost level fails' ].
	^ self level: aLevel + 1 handlingAt: aHandler cells: cells
]

{ #category : #example }
ConformanceNestedChildrenTest class >> newShared [
	"§16.7.16's locations: 1 limit = 0, 2 count = 0, 3 note = nil; 4 holds what C2 read of the note."
	| shared |
	shared := SharedStorage size: 4 initial: 0.
	shared at: 3 put: nil.
	^ shared
]

{ #category : #example }
ConformanceNestedChildrenTest class >> exampleAt: anInteger on: shared raising: aBoolean [
	"§16.7.16's children. C0 raises the limit when aBoolean, and leaves it alone in the contrasting
	example; C2's other work is to record the note it reads."
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [
		Checkpoint reach: #c0NamedLimit.
		aBoolean ifTrue: [ shared at: 1 put: 10 ].
		^ #c0 ].
	anInteger = 2 ifTrue: [
		| text |
		text := (shared at: 3) printString.
		ConformanceClosedChildCase note: 'c2ReadLimit ' , text.
		shared at: 4 put: text.
		^ #c2 ].
	^ [ #(0 1) parallelDo: [ :j | ConformanceNestedChildrenTest exampleGrandchildAt: j on: shared ].
	    #c1 ]
		on: CollectionFailure
		do: [ :failure |
			ConformanceClosedChildCase note: #c1HandlerLimit.
			shared at: 3 put: #recovered.
			failure return: #c1Recovered ]
]

{ #category : #example }
ConformanceNestedChildrenTest class >> exampleGrandchildAt: anInteger on: shared [
	"C1,0 writes the count; C1,1 signals the LimitFailure when the limit is below the count."
	| limit |
	ConformanceClosedChildCase named: 'C1.' , anInteger printString.
	anInteger = 0 ifTrue: [ ^ shared at: 2 put: 1 ].
	limit := shared at: 1.
	ConformanceClosedChildCase note: 'grandchildReadLimit ' , limit printString.
	limit < (shared at: 2) ifTrue: [ (ConformanceChildFailure payload: limit) signal: 'over the limit' ]
]

{ #category : #example }
ConformanceNestedChildrenTest class >> exampleIn: aRole on: shared raising: aBoolean log: aLog [
	"§16.7.16's transaction, its answers logged; an outer handler notes a failure that reached it."
	| outcome |
	ConformanceClosedChildCase named: aRole.
	outcome := Transaction atomic: [
		ConformanceClosedChildCase note: #attemptLimit.
		[ (#(0 1 2) parallelCollect: [ :i | ConformanceNestedChildrenTest exampleAt: i on: shared raising: aBoolean ]) asArray ]
			on: CollectionFailure
			do: [ :failure |
				ConformanceClosedChildCase note: #outerHandlerLimit.
				failure return: #(#outerFailure) ] ].
	outcome do: [ :each | ConformanceClosedChildCase logEntry: each in: aLog ].
	^ #done
]

{ #category : #gate }
ConformanceNestedChildrenTest class >> gatedAt: anInteger by: aGate cells: cells rereading: aBoolean [
	"F-34.3-389's callback. C1 runs three grandchildren gated by aGate and recovers from their failure;
	when aBoolean it then reads the gate itself. C0 and C2 are its siblings: each notes a
	cancellation that would reach it, and C2 is at work from before the nested failure until C1 has
	done its part."
	| answer |
	ConformanceClosedChildCase memberAt: anInteger.
	ConformanceClosedChildCase note: 'ran389 C' , anInteger printString.
	anInteger = 1 ifFalse: [
		^ [ cells at: anInteger + 1 put: #sibling.
		    anInteger = 2 ifTrue: [ Checkpoint reach: #c2Working389. Checkpoint reach: #c2Waits389 ].
		    #sibling ]
			ifCurtailed: [ ConformanceClosedChildCase note: #siblingCancelled389 ] ].
	answer := [ #(0 1 2) parallelDo: [ :j | ConformanceNestedChildrenTest gatedGrandchildAt: j by: aGate ].
		#allRan ]
			on: CollectionFailure
			do: [ :failure |
				ConformanceClosedChildCase note: 'handled389 ' , failure cancellation notNil printString.
				failure return: #recovered ].
	cells at: 2 put: answer.
	Checkpoint reach: #c1Recovered389.
	aBoolean ifTrue: [ aGate at: 1 ].
	ConformanceClosedChildCase note: #c1Done389.
	^ answer
]

{ #category : #gate }
ConformanceNestedChildrenTest class >> gatedGrandchildAt: anInteger by: aGate [
	"While aGate is closed (0) grandchild 0 fails and the others work on until the cancellation derived
	from that failure reaches them, which they note."
	ConformanceClosedChildCase named: 'C1.' , anInteger printString.
	ConformanceClosedChildCase note: 'ran389 C1.' , anInteger printString.
	anInteger = 0 ifTrue: [ Checkpoint reach: #grandchild0Named389 ].
	(aGate at: 1) = 0 ifFalse: [ ^ self ].
	anInteger = 0 ifTrue: [ (ConformanceChildFailure payload: 0) signal: 'the gate is closed' ].
	[ ConformanceClosedChildCase note: 'works389 C1.' , anInteger printString.
	  ConformanceClosedChildCase spinUntilCancelled ]
		ifCurtailed: [ ConformanceClosedChildCase note: 'cancelled389 C1.' , anInteger printString ]
]

{ #category : #gate }
ConformanceNestedChildrenTest class >> gatedIn: aRole by: aGate cells: cells rereading: aBoolean log: aLog [
	"F-34.3-389's transaction, its answers logged."
	| answers |
	ConformanceClosedChildCase named: aRole.
	answers := Transaction atomic: [
		ConformanceClosedChildCase note: #attempt389.
		#(0 1 2) parallelCollect: [ :i | ConformanceNestedChildrenTest gatedAt: i by: aGate cells: cells rereading: aBoolean ] ].
	answers do: [ :each | ConformanceClosedChildCase logEntry: each in: aLog ].
	^ #done
]

{ #category : #support }
ConformanceNestedChildrenTest >> contentsOf: cells [
	"The contents of the SharedStorage cells, as an Array."
	^ ((1 to: cells size) collect: [ :i | cells at: i ]) asArray
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testARecursiveConstructionThreeLevelsDeep [
	<conforms: 'F-34.3-380'>
	| region directory discarded script var during sequential outcome |
	"§34.3 'a recursive parallelCollect: inside atomic:, three levels deep, as in §4.22.11: the result
	equal to that of sequential construction, no node visible to another process before the outer
	commit, and an outer abort discarding every node' (§16.7.15; ADR-020 H.6), order
	recursiveConstructionUnpublished: every builder registers its node in a shared directory. While
	the transaction is held at #atomicBeforeCommit, its whole tree built, the directory is empty for
	the test; after the commit it holds all eleven nodes, and the tree has the shape that the same
	construction by collect: has. The same transaction ended by an Error leaves the directory empty."
	region := SharedRegion create.
	directory := SharedStorage size: 11 initial: nil.
	script := ScheduleScript named: #recursiveConstructionUnpublished.
	script checkpoint: #atomicBeforeCommit for: 'parent380' occurrence: 1.
	script checkpoint: #directoryRead380.
	script order: #directoryRead380 before: #atomicBeforeCommit.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceNestedChildrenTest buildIn: 'parent380' region: region directory: directory ].
		Checkpoint await: #atomicBeforeCommit.
		during := self contentsOf: directory.
		Checkpoint reach: #directoryRead380.
		self assert: #done equals: task observation value ].
	self assert: (during allSatisfy: [ :each | each isNil ]).
	self assert: (1 to: 11) asArray equals: ((self contentsOf: directory) collect: [ :each | each at: 1 ]).
	sequential := ConformanceNestedChildrenTest
		build: ConformanceNestedChildrenTest treePlan
		in: region
		registering: (SharedStorage size: 11 initial: nil)
		parallel: false.
	self
		assert: (ConformanceNestedChildrenTest shapeOf: sequential)
		equals: (ConformanceNestedChildrenTest shapeOf: (directory at: 1)).
	discarded := SharedStorage size: 11 initial: nil.
	outcome := [ Transaction atomic: [
			ConformanceNestedChildrenTest build: ConformanceNestedChildrenTest treePlan in: region registering: discarded parallel: true.
			(discarded at: 4) isNil ifFalse: [ Error signal: 'the outer transaction fails' ] ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: 'the outer transaction fails' equals: outcome.
	self assert: ((self contentsOf: discarded) allSatisfy: [ :each | each isNil ])
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testACounterFollowsTheFamilysLogicalOrder [
	<conforms: 'F-34.3-381'>
	| counter log |
	"§34.3 'children at two levels of a transaction each incrementing one shared counter and answering
	the value read: the answers in the depth-first logical order of the family, whatever the physical
	order (§16.7.15)': a member reads before its own collection, its grandchildren in it and the
	member after it, so the fifteen values run through the family depth first."
	counter := self newCell: 0.
	log := self newLog.
	ConformanceNestedChildrenTest countIn: 'parent381a' on: counter log: log.
	self assert: (0 to: 14) asArray equals: (self entriesOf: log).
	self assert: 15 equals: (counter at: 1)
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testACounterFollowsTheLogicalOrderWithMembersAhead [
	<conforms: 'F-34.3-381'>
	| counter log script |
	"F-34.3-381, order nestedCountersMembersAhead: C0 is held until C1 and C2 have read the counter
	ahead of it and wait at their own collections, and C0's grandchild 0 until grandchild 1 has
	completed ahead of it. What they read is stale at their turns, and the answers are the same."
	self skipUnlessAhead: 2.
	counter := self newCell: 0.
	log := self newLog.
	script := ScheduleScript named: #nestedCountersMembersAhead.
	script checkpoint: #c0Named381 for: 'C0' occurrence: 1.
	script checkpoint: #membersWait381.
	script order: #membersWait381 before: #c0Named381.
	script checkpoint: #grandchild0Named381 for: 'C0.0' occurrence: 1.
	script checkpoint: #childCompleted for: 'C0.1' occurrence: 1.
	script order: #childCompleted before: #grandchild0Named381.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceNestedChildrenTest countIn: 'parent381b' on: counter log: log ].
		self waitUntil: [ (self isProcessNamed: 'C1' waitingOn: #turn) and: [ self isProcessNamed: 'C2' waitingOn: #turn ] ].
		Checkpoint reach: #membersWait381.
		self assert: #done equals: task observation value ].
	self assert: (0 to: 14) asArray equals: (self entriesOf: log).
	self assert: 15 equals: (counter at: 1)
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testAHandledGrandchildFailureStaysInItsMember [
	<conforms: 'F-34.3-382'>
	| members grandchildren discardedMembers discardedGrandchildren answers outcome |
	"§34.3 'a grandchild failure handled by its parent child inside a transaction: after the outer
	commit the grandchild's writes absent, the earlier grandchild's contribution and the handler's
	writes present, no failure in the outer operation, and no sibling of the parent child cancelled
	on its account' (§16.7.15 'A nested failure that C_i handles is not a failure of the parent's
	operation'). Then the same operation in a transaction that an Error ends: nothing of any level is
	left (§20.8, §4.22.9)."
	members := SharedStorage size: 3 initial: #untouched.
	grandchildren := SharedStorage size: 9 initial: #untouched.
	answers := Transaction atomic: [
		#(1 2 3) parallelCollect: [ :i |
			ConformanceNestedChildrenTest member: i failing: 2 handling: true members: members grandchildren: grandchildren ] ].
	self assert: #(#allSucceeded #handled #allSucceeded) asArray equals: answers asArray.
	self assert: #(#member #handler #member) asArray equals: (self contentsOf: members).
	self
		assert: #(#grandchild #grandchild #grandchild #grandchild #grandchild #untouched #grandchild #grandchild #grandchild) asArray
		equals: (self contentsOf: grandchildren).
	self assert: 0 equals: (self arrivalsAt: #curtailed).
	discardedMembers := SharedStorage size: 3 initial: #untouched.
	discardedGrandchildren := SharedStorage size: 9 initial: #untouched.
	outcome := [ Transaction atomic: [
			#(1 2 3) parallelCollect: [ :i |
				ConformanceNestedChildrenTest member: i failing: 2 handling: true members: discardedMembers grandchildren: discardedGrandchildren ].
			Error signal: 'the outer transaction fails' ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: 'the outer transaction fails' equals: outcome.
	self assert: ((self contentsOf: discardedMembers) allSatisfy: [ :each | each == #untouched ]).
	self assert: ((self contentsOf: discardedGrandchildren) allSatisfy: [ :each | each == #untouched ])
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testAnEscapingGrandchildFailureDiscardsItsMember [
	<conforms: 'F-34.3-383'>
	| members grandchildren entry nested |
	"§34.3 'a grandchild failure escaping its parent child: the child's whole contribution absent,
	including the accepted contributions of its successful grandchildren, and the outer aggregate's
	entry for the child being the reconstruction of the nested aggregate, with the grandchild's
	failure among its entries within the declared limits (§19.11.9, §27.6.6)'."
	members := SharedStorage size: 3 initial: #untouched.
	grandchildren := SharedStorage size: 9 initial: #untouched.
	entry := Transaction atomic: [
		[ #(1 2) parallelCollect: [ :i |
			ConformanceNestedChildrenTest member: i failing: 2 handling: false members: members grandchildren: grandchildren ].
		  nil ]
			on: CollectionFailure
			do: [ :failure |
				self assert: #(2) asArray equals: failure positions asArray.
				failure return: failure failures first ] ].
	self assert: #(#member #untouched #untouched) asArray equals: (self contentsOf: members).
	self
		assert: #(#grandchild #grandchild #grandchild #untouched #untouched #untouched #untouched #untouched #untouched) asArray
		equals: (self contentsOf: grandchildren).
	self assert: #CollectionFailure equals: entry className.
	nested := entry causes detect: [ :each | each className == #ConformanceChildFailure ] ifNone: [ nil ].
	self assert: nested notNil description: 'the grandchild''s failure is not in the member''s entry'.
	self assert: 'the grandchild fails' equals: nested messageText.
	self assert: 7 equals: (nested fieldAt: #payload ifAbsent: [ nil ]).
	self deny: entry isTruncated
]

{ #category : #running }
ConformanceNestedChildrenTest >> assertCancelled: cells log: aLog [
	"F-34.3-384's outcome: C0's failure alone with the cancellation retained, no write of C1 or of a
	grandchild, and every grandchild that began settled before the aggregate was delivered."
	| delivered |
	self assert: #(1 true) asArray equals: (self entriesOf: aLog).
	self assert: ((self contentsOf: cells) allSatisfy: [ :each | each == #untouched ]).
	self assert: 1 equals: (self arrivalsAt: #delivered384).
	self assert: (self arrivalsAt: #begun384) equals: (self arrivalsAt: #settled384).
	delivered := self indexOf: #delivered384 occurrence: 1.
	1 to: (self arrivalsAt: #settled384) do: [ :k |
		self assert: (self indexOf: #settled384 occurrence: k) < delivered ]
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testACancelledMembersGrandchildrenSettleFirst [
	<conforms: 'F-34.3-384'>
	| cells log |
	"§34.3 'cancellation of a child after an earlier sibling's established failure reaching that
	child's unfinished grandchildren, all of which settle before the outer aggregate is delivered and
	none of whose writes survive' (§16.7.12, §16.7.15 'A derived cancellation of C_i reaches the
	descendants of C_i'): the grandchildren work until a cancellation reaches them, so the
	transaction ends only if it does."
	cells := SharedStorage size: 4 initial: #untouched.
	log := self newLog.
	ConformanceNestedChildrenTest cancelIn: 'parent384a' cells: cells log: log.
	self assertCancelled: cells log: log
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testACandidateWaitingAtItsCollectionIsCancelled [
	<conforms: 'F-34.3-384'>
	| cells log script |
	"F-34.3-384, order nestedCancellationOfACandidate: C0 is held until C1 waits for its turn at its
	own collection (ADR-020 H.6); C0's failure, established, cancels it there (J.3)."
	self skipUnlessAhead: 1.
	cells := SharedStorage size: 4 initial: #untouched.
	log := self newLog.
	script := ScheduleScript named: #nestedCancellationOfACandidate.
	script checkpoint: #c0Named384 for: 'C0' occurrence: 1.
	script checkpoint: #c1Waits384.
	script order: #c1Waits384 before: #c0Named384.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceNestedChildrenTest cancelIn: 'parent384b' cells: cells log: log ].
		self waitUntil: [ self isProcessNamed: 'C1' waitingOn: #turn ].
		Checkpoint reach: #c1Waits384.
		self assert: #done equals: task observation value ].
	self assertCancelled: cells log: log
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testAFailureDiscardsWhatItEscapesAtEachLevel [
	<conforms: 'F-34.3-385'>
	"§34.3 'atomicNested: evaluated inside a collection callback of a transaction, and a parallel
	collection invoked inside an atomicNested: block: an escaping failure discarding exactly the
	contribution of the closed child that it escapes, at each level' (§20.14, §16.7.15): atomic:, a
	callback, a layer, a callback and a layer lie in each other, each writes its cell, and the
	innermost fails. Handled around level h, the failure discards the cells of the levels h to 5 and
	keeps the others; the cell of a collection's first callback, 6 on level 2 and 7 on level 4, stays
	exactly where the level that invoked the collection does."
	1 to: 5 do: [ :handler |
		| cells var expected |
		cells := SharedStorage size: 8 initial: #untouched.
		self assert: handler equals: (ConformanceNestedChildrenTest level: 1 handlingAt: handler cells: cells).
		expected := (1 to: 5) collect: [ :level | level < handler ifTrue: [ #written ] ifFalse: [ #untouched ] ].
		expected := expected asArray
			, (Array
				with: (handler >= 2 ifTrue: [ #sibling ] ifFalse: [ #untouched ])
				with: (handler >= 4 ifTrue: [ #sibling ] ifFalse: [ #untouched ])
				with: handler).
		self assert: expected equals: (self contentsOf: cells) ]
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testTheNestedExample [
	<conforms: 'F-34.3-386'>
	| var shared var log |
	"§34.3 'the nested example of §16.7.16: C1 establishing success without running its handler,
	shared.note remaining nil, and no LimitFailure delivered, aggregated, or traced at either level'.
	Its contrast, where C0 leaves the limit alone: C1 succeeds with its recovery, the count and the
	note are published, and the outer operation reports no failure and cancels nothing."
	shared := ConformanceNestedChildrenTest newShared.
	log := self newLog.
	ConformanceNestedChildrenTest exampleIn: 'parent386a' on: shared raising: true log: log.
	self assert: #(#c0 #c1 #c2) asArray equals: (self entriesOf: log).
	self assert: #(10 1 nil 'nil') asArray equals: (self contentsOf: shared).
	self assert: 0 equals: (self arrivalsAt: #c1HandlerLimit).
	self assert: 0 equals: (self arrivalsAt: #outerHandlerLimit).
	shared := ConformanceNestedChildrenTest newShared.
	log := self newLog.
	ConformanceNestedChildrenTest exampleIn: 'parent386b' on: shared raising: false log: log.
	self assert: #(#c0 #c1Recovered #c2) asArray equals: (self entriesOf: log).
	self assert: #(0 1 #recovered '#recovered') asArray equals: (self contentsOf: shared).
	self assert: 0 equals: (self arrivalsAt: #outerHandlerLimit)
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testACandidateWaitsAtItsNestedCollection [
	| shared log script var early |
	"§16.7.16's example with C1 run before C0 is accepted, order nestedExampleCandidateWaits: C1 reaches
	its collection as a candidate and waits there for its turn (ADR-020 H.6), so no grandchild runs
	on a prediction about C0, and none reads another limit than C0's. F-34.3-387, whose candidate
	establishes a nested failure conditionally, is of a variant not used (class comment); the
	outcome is that of its counterpart, F-34.3-386."
	self skipUnlessAhead: 1.
	shared := ConformanceNestedChildrenTest newShared.
	log := self newLog.
	script := ScheduleScript named: #nestedExampleCandidateWaits.
	script checkpoint: #c0NamedLimit for: 'C0' occurrence: 1.
	script checkpoint: #c1WaitsLimit.
	script order: #c1WaitsLimit before: #c0NamedLimit.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceNestedChildrenTest exampleIn: 'parent387' on: shared raising: true log: log ].
		self waitUntil: [ self isProcessNamed: 'C1' waitingOn: #turn ].
		early := (self notesBeginningWith: 'grandchildReadLimit ') size.
		Checkpoint reach: #c1WaitsLimit.
		self assert: #done equals: task observation value ].
	self assert: 0 equals: early.
	self assert: #(#c0 #c1 #c2) asArray equals: (self entriesOf: log).
	self assert: #(10 1 nil 'nil') asArray equals: (self contentsOf: shared).
	self assert: ((self notesBeginningWith: 'grandchildReadLimit ') allSatisfy: [ :each | each == #'grandchildReadLimit 10' ]).
	self assert: 0 equals: (self arrivalsAt: #c1HandlerLimit)
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testAnInvalidatedNestedFailureTakesItsRecoveryAlong [
	<conforms: 'F-34.3-388'>
	| shared log script var during |
	"§34.3 'a nested failure handled inside a child that has established success, its supporting read
	invalidated before outer publication: the child's success, the handler's writes, and the later
	children that read them invalidated, and the published state that of a serial execution in logical
	order' (§16.7.16 'Contrasting valid failure', §16.7.11), order nestedFailureInvalidated: the
	contrasting example runs to #atomicBeforeCommit, C1 established with its handler's note and C2
	with what it read of it. There the test publishes limit := 5. The commit finds the failed
	grandchild's read stale, and the second attempt publishes what a serial execution after that
	write does: no failure, no note, and a C2 that read none."
	shared := ConformanceNestedChildrenTest newShared.
	log := self newLog.
	script := ScheduleScript named: #nestedFailureInvalidated.
	script checkpoint: #atomicBeforeCommit for: 'parent388' occurrence: 1.
	script checkpoint: #limitWritten388.
	script order: #limitWritten388 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent388' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceNestedChildrenTest exampleIn: 'parent388' on: shared raising: false log: log ].
		Checkpoint await: #atomicBeforeCommit.
		during := self contentsOf: shared.
		shared at: 1 put: 5.
		Checkpoint reach: #limitWritten388.
		self assert: #done equals: task observation value ].
	self assert: #(0 0 nil 0) asArray equals: during.
	self assert: #(#c0 #c1 #c2) asArray equals: (self entriesOf: log).
	self assert: #(5 1 nil 'nil') asArray equals: (self contentsOf: shared).
	self assert: 2 equals: (self arrivalsAt: #attemptLimit).
	self assert: 1 equals: (self arrivalsAt: #c1HandlerLimit).
	self assertPassOf: #childEstablished occurrence: 5 before: #atomicBeforeCommit occurrence: 1.
	self assertPassOf: #c1HandlerLimit occurrence: 1 before: #'c2ReadLimit #recovered' occurrence: 1.
	self assertPassOf: #'c2ReadLimit #recovered' occurrence: (self arrivalsAt: #'c2ReadLimit #recovered') before: #attemptLimit occurrence: 2.
	self assert: 0 equals: (self arrivalsAt: #outerHandlerLimit)
]

{ #category : #running }
ConformanceNestedChildrenTest >> gatedScriptNamed: aSymbol [
	"F-34.3-389's script: grandchild 0 fails only when its siblings and C2, its member's sibling, are at
	work, and C2 works on until C1 has done its part."
	| script |
	script := ScheduleScript named: aSymbol.
	script checkpoint: #grandchild0Named389 for: 'C1.0' occurrence: 1.
	script checkpoint: #'works389 C1.1' for: 'C1.1' occurrence: 1.
	script checkpoint: #'works389 C1.2' for: 'C1.2' occurrence: 1.
	script checkpoint: #c2Working389 for: 'C2' occurrence: 1.
	script order: #'works389 C1.1' before: #grandchild0Named389.
	script order: #'works389 C1.2' before: #grandchild0Named389.
	script order: #c2Working389 before: #grandchild0Named389.
	script checkpoint: #c2Waits389 for: 'C2' occurrence: 1.
	script checkpoint: #c1Done389 for: 'C1' occurrence: 1.
	script order: #c1Done389 before: #c2Waits389.
	^ script
]

{ #category : #running }
ConformanceNestedChildrenTest >> assertUngated: cells log: aLog again: aSymbol [
	"F-34.3-389's outcome: the grandchildren were cancelled once, before the second pass of aSymbol,
	ran again after it and all succeeded, and no cancellation reached C0 or C2."
	self assert: #(#sibling #allRan #sibling) asArray equals: (self entriesOf: aLog).
	self assert: #(#sibling #allRan #sibling) asArray equals: (self contentsOf: cells).
	self assert: #(#'handled389 true') asArray equals: (self notesBeginningWith: 'handled389 ').
	self assert: 0 equals: (self arrivalsAt: #siblingCancelled389).
	#('C1.1' 'C1.2') do: [ :name |
		| ran cancelled |
		ran := ('ran389 ' , name) asSymbol.
		cancelled := ('cancelled389 ' , name) asSymbol.
		self assert: 1 equals: (self arrivalsAt: cancelled).
		self assertPassOf: cancelled occurrence: 1 before: aSymbol occurrence: 2.
		self assertPassOf: aSymbol occurrence: 2 before: ran occurrence: (self arrivalsAt: ran) ]
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testANestedDerivedCancellationGoesWithARetry [
	<conforms: 'F-34.3-389'>
	| gate cells log script |
	"§34.3 'removal of a nested derived cancellation when the grandchild failure that supports it is
	invalidated, the cancelled grandchildren executing again and no cancellation reaching a sibling of
	their parent' (§16.7.12, §16.7.15 'Cancellation derived from a nested outcome is attempt-local at
	its own level'), order nestedCancellationRetried: grandchild 0 fails on the closed gate and its
	siblings are cancelled while C2 works on. The test opens the gate at #atomicBeforeCommit; the
	transaction runs again, and every grandchild succeeds."
	self skipUnlessAhead: 2.
	gate := self newCell: 0.
	cells := SharedStorage size: 3 initial: #untouched.
	log := self newLog.
	script := self gatedScriptNamed: #nestedCancellationRetried.
	script checkpoint: #atomicBeforeCommit for: 'parent389a' occurrence: 1.
	script checkpoint: #gateOpened389.
	script order: #gateOpened389 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent389a' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceNestedChildrenTest gatedIn: 'parent389a' by: gate cells: cells rereading: false log: log ].
		Checkpoint await: #atomicBeforeCommit.
		gate at: 1 put: 1.
		Checkpoint reach: #gateOpened389.
		self assert: #done equals: task observation value ].
	self assert: 2 equals: (self arrivalsAt: #attempt389).
	self assertUngated: cells log: log again: #attempt389
]

{ #category : #tests }
ConformanceNestedChildrenTest >> testANestedDerivedCancellationGoesWithItsMembersReexecution [
	<conforms: 'F-34.3-389'>
	| gate cells log script |
	"F-34.3-389 with the narrower recovery of §16.7.15 ('re-execution of the enclosing child from its
	entry checkpoint'), order nestedCancellationReexecuted: C1 has recovered from the nested failure
	and is held while the test opens the gate. It then reads the gate, whose new value contradicts
	what its failed grandchild read, and runs again alone (ADR-020 E.2, H.6): the transaction has one
	attempt and C0 one execution."
	self skipUnlessAhead: 2.
	gate := self newCell: 0.
	cells := SharedStorage size: 3 initial: #untouched.
	log := self newLog.
	script := self gatedScriptNamed: #nestedCancellationReexecuted.
	script checkpoint: #c1Recovered389 for: 'C1' occurrence: 1.
	script checkpoint: #gateOpened389.
	script order: #gateOpened389 before: #c1Recovered389.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceNestedChildrenTest gatedIn: 'parent389b' by: gate cells: cells rereading: true log: log ].
		Checkpoint await: #c1Recovered389.
		gate at: 1 put: 1.
		Checkpoint reach: #gateOpened389.
		self assert: #done equals: task observation value ].
	self assert: 1 equals: (self arrivalsAt: #attempt389).
	self assert: 1 equals: (self arrivalsAt: #'ran389 C0').
	self assertUngated: cells log: log again: #'ran389 C1'
]
