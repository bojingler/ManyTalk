"The shared-region rows of §34.3 (D25; spec §4.5, §4.14.5, §3.3–3.4; ADR-019 J, D.2, D.5, Q.1):
an object of a shared region read and written through its methods by several futures, each
slot access linearizable (F-34.3-224); a store of a process-owned reference refused before the
slot changes (F-34.3-225); a read-only borrow of the region suspending writes through every
alias while reads proceed (F-34.3-226, order writesDuringReadOnlyRegionBorrow); a compound update
under Transaction atomic: never observed in part by ordinary readers (F-34.3-227); and allocation
into the region by a future that holds nothing but the region (F-34.3-228). The objects are
ConformanceRegionSlots allocated with SharedRegion >> allocateDuring:; futures share them as
boundary-shareable references and report through logs of their own. Skeletons of WS-D5's round
1: every test skips until WS-A9.4 (shared regions, which follow WS-T2.2's striped orecs);
F-34.3-227 names WS-T2.2 as well — and named WS-T1.2, which has merged —, as ADR-019 R's slice
table does."
Class {
	#name : #ConformanceSharedRegionTest,
	#superclass : #ConformanceSharedAccessCase,
	#category : 'Conformance-SharedAccess'
}

{ #category : #tasks }
ConformanceSharedRegionTest class >> write: aWriter rounds: anInteger into: aSlots log: aLog [
	"F-34.3-224's future: in each round k write aWriter * 1000 + k into slot a and then slot b of
	aSlots through its methods, and read each back after its write; log every value read."
	1 to: anInteger do: [ :k |
		| value |
		value := aWriter * 1000 + k.
		aSlots a: value.
		ConformanceSharedAccessCase logEntry: aSlots a in: aLog.
		aSlots b: value.
		ConformanceSharedAccessCase logEntry: aSlots b in: aLog.
		Processor yield ].
	^ #wrote
]

{ #category : #tasks }
ConformanceSharedRegionTest class >> incrementBoth: first and: second times: anInteger [
	"F-34.3-227's writer: anInteger transactions, each setting first's and second's a to one
	value above first's."
	1 to: anInteger do: [ :k |
		Transaction atomic: [
			| next |
			next := first a + 1.
			first a: next.
			second a: next ].
		Processor yield ].
	^ #wrote
]

{ #category : #tasks }
ConformanceSharedRegionTest class >> readPairsOf: first and: second times: anInteger [
	"F-34.3-227's ordinary reader: anInteger times read first's a and then second's a outside any
	transaction; answer how often the second was below the first — a partly observed commit."
	| var violations |
	violations := 0.
	1 to: anInteger do: [ :k |
		| x y |
		x := first a.
		y := second a.
		y < x ifTrue: [ violations := violations + 1 ].
		Processor yield ].
	^ violations
]

{ #category : #checks }
ConformanceSharedRegionTest >> assertCoherentReads: anArray by: aWriter writers: aCount rounds: anInteger [
	"F-34.3-224's check of one future's reads, two per round (slot a, then slot b): every value
	read is the initial 0 or a value some writer wrote; per slot and per writer, the values this
	future read never go back in that writer's order — the order of one total order of the slot's
	accesses —; and after its own k-th write a future never reads an older value of its own."
	#(1 2) do: [ :slot |
		| reads |
		reads := (slot to: anArray size by: 2) collect: [ :i | anArray at: i ].
		reads doWithIndex: [ :value :round |
			self assert: (value = 0 or: [
				(value // 1000 between: 1 and: aCount) and: [ value \\ 1000 between: 1 and: anInteger ] ]).
			value // 1000 = aWriter ifTrue: [ self assert: value \\ 1000 >= round ] ].
		1 to: aCount do: [ :writer |
			| own |
			own := (reads select: [ :value | value // 1000 = writer ]) collect: [ :value | value \\ 1000 ].
			1 to: own size - 1 do: [ :i | self assert: (own at: i) <= (own at: i + 1) ] ] ]
]

{ #category : #tests }
ConformanceSharedRegionTest >> testSlotAccessesOfARegionObjectAreLinearizable [
	<conforms: 'F-34.3-224'>
	| shared slots logs futures |
	"§34.3 'an ordinary object allocated in a shared region read and written through its methods by
	several processes, each slot access linearizable' (§4.14.5 'Access', §3.3; ADR-019 J.3, D.2):
	four futures share one ConformanceRegionSlots of a shared region; in each of twenty rounds a
	future writes its own increasing value into slot a and slot b through a: and b:, reading each
	back through a and b. Every value read was written by some future or is the initial one; per
	slot, the values a future read of each writer never go back in that writer's order, and after
	its own write a future reads that value or a later one — each read and write one event of one
	total order of the slot's accesses. The soak runs it under both executors."
	self skip: 'needs WS-A9.4 (ADR-019 R)'.
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 0 b: 0 ].
	logs := (1 to: 4) collect: [ :writer | self newLog ].
	futures := (1 to: 4) collect: [ :writer |
		| log |
		log := logs at: writer.
		[ ConformanceSharedRegionTest write: writer rounds: 20 into: slots log: log ] future ].
	futures do: [ :each | self assert: #wrote equals: each value ].
	1 to: 4 do: [ :writer |
		| reads |
		reads := self entriesOf: (logs at: writer).
		self assert: 40 equals: reads size.
		self assertCoherentReads: reads by: writer writers: 4 rounds: 20 ]
]

{ #category : #tests }
ConformanceSharedRegionTest >> testStoringAnOwnedReferenceIntoARegionObjectFails [
	<conforms: 'F-34.3-225'>
	| shared slots other owned reference |
	"§34.3 'a store of an exclusively owned reference into an object of a shared region failing
	with BoundaryViolation before changing the slot' (§4.14.5 'Stored references'; ADR-019 J.4):
	storing a process-owned Array into a shared region's object — through its method, through
	instVarAt:put:, and embedded in a value — fails with BoundaryViolation and the slot keeps its
	value. A value, a SharedReference and another object of a shared region are stored."
	self skip: 'needs WS-A9.4 (ADR-019 R)'.
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	other := shared allocateDuring: [ ConformanceRegionSlots a: 3 b: 4 ].
	owned := Array with: #owned.
	self should: [ slots a: owned ] raise: BoundaryViolation.
	self assert: 1 equals: slots a.
	self should: [ slots instVarAt: 2 put: owned ] raise: BoundaryViolation.
	self assert: 2 equals: slots b.
	self should: [ slots a: 1 -> owned ] raise: BoundaryViolation.
	self assert: 1 equals: slots a.
	slots a: 42.
	self assert: 42 equals: slots a.
	slots a: 'text'.
	self assert: 'text' equals: slots a.
	reference := SharedStorage size: 1 initial: 0.
	slots a: reference.
	self assert: slots a == reference.
	slots b: other.
	self assert: slots b == other.
	self assert: 3 equals: slots b a.
	self assert: { #owned } equals: owned
]

{ #category : #tests }
ConformanceSharedRegionTest >> testWritesDuringAReadOnlyRegionBorrowAreSuspended [
	<conforms: 'F-34.3-226'>
	| shared slots log script var reader |
	"§34.3 'a read-only borrow of a shared region suspending writes to its objects through every
	alias while reads proceed', order writesDuringReadOnlyRegionBorrow (§4.14.5 'Management',
	§4.15.5–4.15.6; ADR-019 J.6, I.1): the manager lends the whole shared region read-only to a
	child. While the child holds — the script holds it after its own checks —, writes through the
	child's alias, the manager's and a future's are AccessSuspended, and every one of them reads;
	after the child settled and its #leaseReturned passed, the manager and a future write
	again."
	self skip: 'needs WS-A9.4 (ADR-019 R)'.
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	log := self newLog.
	script := ScheduleScript named: #writesDuringReadOnlyRegionBorrow.
	script thread: 'reader226' sequence: #(#readerChecked226 #readerResumes226).
	script sequence: #(#managerStarts226 #managerChecked226).
	script checkpoint: #leaseReturned for: 'reader226'.
	script checkpoint: #managerJoined226.
	script order: #readerChecked226 before: #managerStarts226.
	script order: #managerChecked226 before: #readerResumes226.
	script order: #leaseReturned before: #managerJoined226.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			reader := scope
				fork: [
					Processor activeProcess name: 'reader226'.
					ConformanceSharedAccessCase logEntry: slots a in: log.
					ConformanceSharedAccessCase logEntry: (ConformanceSharedAccessCase faultOf: [ slots a: #child ]) in: log.
					Checkpoint reach: #readerChecked226.
					Checkpoint reach: #readerResumes226.
					#read ]
				under: (BorrowRequest readOnly: shared control wholeRegionFootprint).
			Checkpoint reach: #managerStarts226.
			self assert: 1 equals: slots a.
			self assert: #AccessSuspended equals: (ConformanceSharedAccessCase faultOf: [ slots a: #manager ]).
			self assert: #AccessSuspended equals: [ ConformanceSharedAccessCase faultOf: [ slots b: #future ] ] future value.
			self assert: 2 equals: [ slots b ] future value.
			Checkpoint reach: #managerChecked226.
			scope join.
			Checkpoint reach: #managerJoined226.
			self assert: #read equals: reader value ] ].
	self assert: { 1. #AccessSuspended } equals: (self entriesOf: log).
	slots a: #manager.
	self assert: #manager equals: slots a.
	self assert: #ok equals: [ ConformanceSharedAccessCase faultOf: [ slots b: #future ] ] future value.
	self assert: #future equals: slots b
]

{ #category : #tests }
ConformanceSharedRegionTest >> testACompoundUpdateIsNeverObservedInPart [
	<conforms: 'F-34.3-227'>
	| shared first second writers readers |
	"§34.3 'a compound update of objects of a shared region atomic inside a transaction and never
	partially observed by ordinary readers' (§3.3–3.4, §4.14.5 'Compound operations'; ADR-019 J.5,
	D.2, D.5): two writers set the a slots of two objects of a shared region to one increasing
	value inside Transaction atomic: — first's, then second's —, while two ordinary readers read
	first's slot and then second's outside any transaction. A commit publishes both writes as one
	event and an ordinary read never observes it in part, so a reader that saw a value in first
	never finds an older one in second afterwards; every increment lands. The soak runs it under
	both executors."
	self skip: 'needs WS-T2.2, WS-A9.4 (ADR-019 R)'.
	shared := SharedRegion create.
	first := shared allocateDuring: [ ConformanceRegionSlots a: 0 b: nil ].
	second := shared allocateDuring: [ ConformanceRegionSlots a: 0 b: nil ].
	writers := (1 to: 2) collect: [ :i | [ ConformanceSharedRegionTest incrementBoth: first and: second times: 10 ] future ].
	readers := (1 to: 2) collect: [ :i | [ ConformanceSharedRegionTest readPairsOf: first and: second times: 50 ] future ].
	readers do: [ :each | self assert: 0 equals: each value ].
	writers do: [ :each | self assert: #wrote equals: each value ].
	self assert: 20 equals: first a.
	self assert: 20 equals: second a
]

{ #category : #tests }
ConformanceSharedRegionTest >> testAFutureHoldingOnlyTheRegionAllocatesIntoIt [
	<conforms: 'F-34.3-228'>
	| before shared made |
	"§34.3 'allocation into a shared region by a process holding only the region capability,
	without conversion of any existing object' (§4.14.5 'Allocation', §4.5; ADR-019 J.2): a future
	whose block captures nothing but the SharedRegion allocates an object into it with
	allocateDuring: and answers it; the creator reaches the object and reads and writes it. An
	object the creator allocated before stays where it was — process-owned —, so storing it into
	the region's object fails with BoundaryViolation, and the creator still writes it."
	self skip: 'needs WS-A9.4 (ADR-019 R)'.
	before := Array with: #before.
	shared := SharedRegion create.
	made := [ shared allocateDuring: [ ConformanceRegionSlots a: #made b: nil ] ] future value.
	self assert: #made equals: made a.
	made a: #written.
	self assert: #written equals: made a.
	self should: [ made b: before ] raise: BoundaryViolation.
	self assert: made b isNil.
	before at: 1 put: #stillOwned.
	self assert: #stillOwned equals: (before at: 1)
]
