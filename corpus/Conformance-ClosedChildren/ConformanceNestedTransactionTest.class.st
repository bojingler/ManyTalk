"The atomicNested: rows of §34.3 (D24; spec §20.14, §20.4, §20.8, §17.2–17.3, §18.1–18.3, §19.9;
ADR-020 B.2, F.5, G, P, R.1): an exception escaping a layer discarding its writes, execution-state
changes and allocations while the enclosing attempt's handler recovers and the outer transaction
commits (F-34.3-219), the flattened atomic: in the same place keeping the handled block's writes
and the original exception (F-34.3-220), a merged layer unpublished until the outer commit and
discarded by an abort after it (F-34.3-221, orders nestedUnpublishedUntilCommit and
nestedDiscardedByOuterAbort), the layer's reconstruction refusing resumption (F-34.3-222) and
belonging to the enclosing attempt (its placement leg), and atomicNested: outside a transaction
behaving as atomic: (F-34.3-223). The layers of F-34.3-219 and F-34.3-220 run in a fork that
holds an allocation lease with a quota, so that the layer can select a lease and charge it; the
scripted orders run the transaction in a task named after its role and bind #nestedMerged,
#atomicBeforeCommit and #atomicRolledBack (ADR-020 P, ADR-019 P).

Written by WS-D6's round 1; every test skips until WS-T3.1 (the layers, ADR-020 B.2 and G) has
merged, the placement leg of F-34.3-222 until WS-X2.1 too (the reconstruction in the enclosing
layer's chunks, F.5). F-34.3-220's test needs nothing of WS-T3.1 — flattening is M5's — and skips
beside F-34.3-219, whose contrast it is, until the slice that verifies both (ADR-020 S); F-34.3-223's
outside behaviour exists since slice M6.0 through the fallback of privateAtomicNested:, and its
test skips until WS-T3.1 builds the primitive's own entry (G.2)."
Class {
	#name : #ConformanceNestedTransactionTest,
	#superclass : #ConformanceClosedChildCase,
	#category : 'Conformance-ClosedChildren'
}

{ #category : #tasks }
ConformanceNestedTransactionTest class >> discardedLayerUnder: growth cell: aCell log: aLog [
	"F-34.3-219's fork, holding the allocation lease growth with a quota of 1000 words: inside
	Transaction atomic: the outer block writes cell 1, an Array the fork owns and an Array it
	allocated itself, binds the DynamicBinding and sets the ProcessLocal; then a layer writes them
	all again, selects growth as its allocation domain — no ensure: restores it — and allocates
	600 words under it into the fork's var cell kept, and signals ConformanceLayerFailure, which
	the outer block's handler receives as a reconstruction and recovers from by writing cell 2.
	After the layer the block records what it finds, allocates another 600 words under growth —
	within the quota only if the layer's charge was refunded with its discard (ADR-020 B.2) — and
	commits. The fork logs, outside the transaction, the handler's text, what the block found
	after the layer, the later allocation's outcome and the committed state."
	| owned binding local var kept outcome |
	owned := Array with: #entry.
	binding := DynamicBinding default: #unbound.
	local := ProcessLocal default: #entry.
	kept := nil.
	outcome := Transaction atomic: [
		| allocated recovered found later |
		allocated := Array with: #entry.
		aCell at: 1 put: #outer.
		owned at: 1 put: #outer.
		allocated at: 1 put: #outer.
		binding privateBind: #outer.
		local value: #outer.
		recovered := [ Transaction atomicNested: [
				aCell at: 1 put: #layer.
				owned at: 1 put: #layer.
				allocated at: 1 put: #layer.
				binding privateBind: #layer.
				local value: #layer.
				AllocationDomain privateSelect: growth.
				kept := Array new: 600.
				ConformanceLayerFailure new signal: 'the layer fails' ] ]
			on: ConformanceLayerFailure
			do: [ :e |
				aCell at: 2 put: #recovered.
				e return: e messageText ].
		found := { aCell at: 1. owned at: 1. allocated at: 1. binding value. local value. AllocationDomain current isNil. kept isNil }.
		later := [ growth allocateDuring: [ Array new: 600 ]. #withinQuota ]
			on: ResourceExhausted
			do: [ :e | e return: #exhausted ].
		{ recovered. found. later. allocated } ].
	ConformanceClosedChildCase logEntry: (outcome at: 1) in: aLog.
	(outcome at: 2) do: [ :each | ConformanceClosedChildCase logEntry: each in: aLog ].
	ConformanceClosedChildCase logEntry: (outcome at: 3) in: aLog.
	ConformanceClosedChildCase logEntry: (aCell at: 1) in: aLog.
	ConformanceClosedChildCase logEntry: (aCell at: 2) in: aLog.
	ConformanceClosedChildCase logEntry: (owned at: 1) in: aLog.
	ConformanceClosedChildCase logEntry: ((outcome at: 4) at: 1) in: aLog.
	ConformanceClosedChildCase logEntry: binding value in: aLog.
	ConformanceClosedChildCase logEntry: local value in: aLog.
	ConformanceClosedChildCase logEntry: kept isNil in: aLog.
	^ #done
]

{ #category : #tasks }
ConformanceNestedTransactionTest class >> flattenedBlockUnder: growth cell: aCell log: aLog [
	"F-34.3-220's fork: F-34.3-219's body with Transaction atomic: in the layer's place — inside a
	transaction a flattened block whose writes are the outer attempt's own (§18.1) — and a handler
	that records whether it received the very object the inner block signalled, still resumable.
	The fork logs what the handler saw, what the block found after the inner block and the
	committed state."
	| owned binding local var kept var signalled outcome |
	owned := Array with: #entry.
	binding := DynamicBinding default: #unbound.
	local := ProcessLocal default: #entry.
	kept := nil.
	signalled := nil.
	outcome := Transaction atomic: [
		| allocated received found |
		allocated := Array with: #entry.
		aCell at: 1 put: #outer.
		owned at: 1 put: #outer.
		allocated at: 1 put: #outer.
		binding privateBind: #outer.
		local value: #outer.
		received := [ Transaction atomic: [
				aCell at: 1 put: #inner.
				owned at: 1 put: #inner.
				allocated at: 1 put: #inner.
				binding privateBind: #inner.
				local value: #inner.
				AllocationDomain privateSelect: growth.
				kept := Array new: 100.
				signalled := ConformanceLayerFailure new.
				signalled signal: 'the inner block fails' ] ]
			on: ConformanceLayerFailure
			do: [ :e |
				aCell at: 2 put: #recovered.
				e return: { e == signalled. e isResumable. e messageText } ].
		found := { aCell at: 1. owned at: 1. allocated at: 1. binding value. local value. AllocationDomain current isNil. kept isNil }.
		AllocationDomain privateSelect: nil.
		{ received. found. allocated } ].
	(outcome at: 1) do: [ :each | ConformanceClosedChildCase logEntry: each in: aLog ].
	(outcome at: 2) do: [ :each | ConformanceClosedChildCase logEntry: each in: aLog ].
	ConformanceClosedChildCase logEntry: (aCell at: 1) in: aLog.
	ConformanceClosedChildCase logEntry: (aCell at: 2) in: aLog.
	ConformanceClosedChildCase logEntry: (owned at: 1) in: aLog.
	ConformanceClosedChildCase logEntry: ((outcome at: 3) at: 1) in: aLog.
	ConformanceClosedChildCase logEntry: binding value in: aLog.
	ConformanceClosedChildCase logEntry: local value in: aLog.
	ConformanceClosedChildCase logEntry: kept isNil in: aLog.
	^ #done
]

{ #category : #tasks }
ConformanceNestedTransactionTest class >> mergeLayerWriting: aCell named: aString [
	"F-34.3-221's first task: inside Transaction atomic: a layer writes aCell and merges; the
	outer block answers. The script holds the commit at #atomicBeforeCommit."
	ConformanceClosedChildCase named: aString.
	^ Transaction atomic: [
		Transaction atomicNested: [ aCell at: 1 put: #merged ].
		#committed ]
]

{ #category : #tasks }
ConformanceNestedTransactionTest class >> mergeLayerThenFailWriting: aCell named: aString [
	"F-34.3-221's second task: inside Transaction atomic: a layer writes aCell and merges; the
	outer block arrives at #afterMerge221, where the script holds it, and signals an Error, which
	aborts the outer attempt and the merged layer's write with it. Answers the text the outside
	handler received."
	ConformanceClosedChildCase named: aString.
	^ [ Transaction atomic: [
			Transaction atomicNested: [ aCell at: 1 put: #merged ].
			Checkpoint reach: #afterMerge221.
			Error signal: 'after the merged layer' ] ]
		on: Error
		do: [ :e | e return: e messageText ]
]

{ #category : #tests }
ConformanceNestedTransactionTest >> testAnEscapingExceptionDiscardsTheLayerAndTheOuterTransactionCommits [
	<conforms: 'F-34.3-219'>
	| region cell log |
	"§34.3 'an exception escaping atomicNested: discarding the child's writes, execution-state
	changes, and allocations while a parent handler recovers and the outer transaction commits'
	(§20.14 'Failure', §20.4, §17.2–17.3, §4.21.4, §27.6.3; ADR-020 B.2, G.4): in a fork that holds
	an allocation lease with a quota of 1000 words, inside Transaction atomic:, a layer writes a
	shared cell, an Array the fork owns and an Array the outer attempt allocated before the layer,
	binds a DynamicBinding, sets a ProcessLocal, selects the lease as its allocation domain,
	allocates 600 words into a cell of the fork, and signals ConformanceLayerFailure. The outer
	block's handler receives the reconstruction and writes a recovery cell. After the layer every
	one of them is at its value before the layer — the outer block's, not the transaction's entry
	value —, the domain is the fork's default again and the allocation unreachable; the outer
	block's later allocation of 600 words stays within the quota, the layer's charge refunded with
	its discard; and the outer commit keeps the outer block's writes and the recovery."
	self skip: 'needs WS-T3.1 (ADR-020 S)'.
	region := OwnedRegion create.
	cell := SharedStorage size: 2 initial: #entry.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceNestedTransactionTest discardedLayerUnder: (authority allocationNamed: #growth) cell: cell log: log ]
			under: ((AllocationRequest into: region named: #growth) withQuota: 1000).
		scope join ].
	self
		assert: { 'the layer fails'.
			#outer. #outer. #outer. #outer. #outer. true. true.
			#withinQuota.
			#outer. #recovered. #outer. #outer. #outer. #outer. true }
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceNestedTransactionTest >> testAFlattenedInnerAtomicKeepsTheHandledBlocksWrites [
	<conforms: 'F-34.3-220'>
	| region cell log |
	"§34.3 'the same scenario with a flattened inner atomic: committing the handled inner block's
	preceding writes' (§18.1, §20.1 'Synchronous nested atomic: blocks are flattened', §20.14's
	last paragraph): F-34.3-219's body with Transaction atomic: in the layer's place. The inner
	block is part of the outer attempt, so its writes, its binding, its process-local value and
	its allocation stay when its exception is handled, and commit with the outer transaction; the
	handler receives the very exception object the inner block signalled, still resumable — no
	boundary reconstructed it."
	self skip: 'needs WS-T3.1 (ADR-020 S)'.
	region := OwnedRegion create.
	cell := SharedStorage size: 2 initial: #entry.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceNestedTransactionTest flattenedBlockUnder: (authority allocationNamed: #growth) cell: cell log: log ]
			under: ((AllocationRequest into: region named: #growth) withQuota: 1000).
		scope join ].
	self
		assert: { true. true. 'the inner block fails'.
			#inner. #inner. #inner. #inner. #inner. false. false.
			#inner. #recovered. #inner. #inner. #inner. #inner. false }
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceNestedTransactionTest >> testAMergedLayerIsUnpublishedUntilTheOuterCommit [
	<conforms: 'F-34.3-221'>
	| cell script var seen |
	"§34.3 'a successful atomicNested: child remaining unpublished until the outer commit', order
	nestedUnpublishedUntilCommit (§20.14 'Success': 'Nothing the child did is published before the
	outer transaction commits'; §20.1, §20.3; ADR-020 B.2, G.3): a task's layer writes a shared
	cell and merges (#nestedMerged); the outer attempt is held at #atomicBeforeCommit, where an
	ordinary reader — the test — still reads the cell's value from before the transaction;
	released, the outer attempt commits and the merged write is visible."
	self skip: 'needs WS-T3.1 (ADR-020 S)'.
	cell := self newCell: #before.
	script := ScheduleScript named: #nestedUnpublishedUntilCommit.
	script checkpoint: #nestedMerged for: 'outer221a' occurrence: 1.
	script checkpoint: #atomicBeforeCommit for: 'outer221a' occurrence: 1.
	script checkpoint: #readerLooked221.
	script order: #nestedMerged before: #atomicBeforeCommit.
	script order: #readerLooked221 before: #atomicBeforeCommit.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceNestedTransactionTest mergeLayerWriting: cell named: 'outer221a' ].
		Checkpoint await: #atomicBeforeCommit.
		seen := cell at: 1.
		Checkpoint reach: #readerLooked221.
		self assert: #committed equals: task observation value ].
	self assert: #before equals: seen.
	self assert: #merged equals: (cell at: 1)
]

{ #category : #tests }
ConformanceNestedTransactionTest >> testAnOuterAbortDiscardsAMergedLayer [
	<conforms: 'F-34.3-221'>
	| cell script var seen |
	"§34.3 'a successful atomicNested: child ... discarded by the outer attempt's abort', order
	nestedDiscardedByOuterAbort (§20.14, §20.3 'Parent retry discards child outcomes from that
	attempt', §16.1; ADR-020 B.2, G.3): a task's layer writes a shared cell and merges
	(#nestedMerged); held after the merge, the outer attempt's write is invisible to an ordinary
	reader; released, the outer block signals an Error, which aborts the outer attempt
	(#atomicRolledBack) and the merged layer's write with it: the cell keeps its value from before
	the transaction and the outside handler receives the Error's text."
	self skip: 'needs WS-T3.1 (ADR-020 S)'.
	cell := self newCell: #before.
	script := ScheduleScript named: #nestedDiscardedByOuterAbort.
	script checkpoint: #nestedMerged for: 'outer221b' occurrence: 1.
	script checkpoint: #afterMerge221 for: 'outer221b' occurrence: 1.
	script checkpoint: #readerLooked221.
	script checkpoint: #atomicRolledBack for: 'outer221b' occurrence: 1.
	script order: #nestedMerged before: #afterMerge221.
	script order: #readerLooked221 before: #afterMerge221.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceNestedTransactionTest mergeLayerThenFailWriting: cell named: 'outer221b' ].
		Checkpoint await: #afterMerge221.
		seen := cell at: 1.
		Checkpoint reach: #readerLooked221.
		self assert: 'after the merged layer' equals: task observation value ].
	self assert: #before equals: seen.
	self assert: #before equals: (cell at: 1)
]

{ #category : #tests }
ConformanceNestedTransactionTest >> testALayersReconstructionCannotBeResumed [
	<conforms: 'F-34.3-222'>
	| outcome originals received |
	"§34.3 'resumption of a reconstructed failure across an atomicNested: boundary signaling
	TransactionBoundaryError' (§20.14 'Failure': 'The reconstructed failure is non-resumable;
	attempted resumption across the boundary signals TransactionBoundaryError'; §18.3; ADR-020
	G.4, O; ADR-019 L.5): inside Transaction atomic: a layer signals ConformanceLayerFailure, a
	resumable exception where it is signalled. The enclosing attempt's handler receives a fresh
	reconstruction — the original's class and message text, another object (the two identity
	hashes the notes record differ) — and resume: on it signals TransactionBoundaryError, which
	the handler catches; the transaction commits."
	self skip: 'needs WS-T3.1 (ADR-020 S)'.
	outcome := Transaction atomic: [
		[ Transaction atomicNested: [
				| original |
				original := ConformanceLayerFailure new.
				ConformanceClosedChildCase note: 'original222 ' , original identityHash printString.
				original signal: 'the layer fails' ] ]
			on: ConformanceLayerFailure
			do: [ :e |
				| resumed |
				ConformanceClosedChildCase note: 'received222 ' , e identityHash printString.
				resumed := [ e resume: 5. #resumed ]
					on: TransactionBoundaryError
					do: [ :refusal | refusal return: #refused ].
				e return: { e class name. e messageText. resumed } ] ].
	self assert: { #ConformanceLayerFailure. 'the layer fails'. #refused } equals: outcome.
	originals := self notesBeginningWith: 'original222 '.
	received := self notesBeginningWith: 'received222 '.
	self assert: 1 equals: originals size.
	self assert: 1 equals: received size.
	self deny: (originals first copyFrom: 13 to: originals first size) = (received first copyFrom: 13 to: received first size)
]

{ #category : #tests }
ConformanceNestedTransactionTest >> testALayersReconstructionBelongsToTheEnclosingAttempt [
	<conforms: 'F-34.3-222'>
	| failure |
	"§34.3 F-34.3-222, the placement of the reconstruction (§20.14: the failure 'is exported and
	reconstructed in the enclosing attempt'; §19.9: 'after a child abort, they belong to the
	parent transaction'; ADR-020 F.2, F.5, G.4): the enclosing attempt keeps the layer's
	reconstructed failure and then aborts with a ConformanceChildFailure that carries it as its
	#survivingReference. The reconstruction was allocated in the enclosing attempt, so the outer
	boundary refuses it, discarded with the attempt: the outside handler receives a descriptive
	TransactionFailure tagged #ConformanceChildFailure with the field omitted. A reconstruction
	allocated outside the attempt would survive, and the delivery would be typed."
	self skip: 'needs WS-T3.1, WS-X2.1 (ADR-020 S)'.
	failure := [ Transaction atomic: [
			| reconstruction |
			reconstruction := [ Transaction atomicNested: [ ConformanceLayerFailure new signal: 'the layer fails' ] ]
				on: ConformanceLayerFailure
				do: [ :e | e return: e ].
			(ConformanceChildFailure payload: 1 reference: reconstruction) signal: 'the outer transaction fails' ] ]
		on: TransactionFailure, ConformanceChildFailure
		do: [ :e | e return: e ].
	self assert: (failure isKindOf: TransactionFailure).
	self assert: failure isDescriptive.
	self assert: #ConformanceChildFailure equals: failure tag.
	self assert: failure description isOmitted
]

{ #category : #tests }
ConformanceNestedTransactionTest >> testAtomicNestedOutsideATransactionBehavesAsAtomic [
	<conforms: 'F-34.3-223'>
	| cell committed aborted |
	"§34.3 'atomicNested: outside a transaction behaving as atomic:' (§20.14 'Outside a
	transaction'; ADR-020 G.2): outside any transaction Transaction atomicNested: runs its block as
	a transaction — Transaction isActive answers true inside it — and commits its write; an
	exception escaping it aborts it, the write undone, and reaches the handler outside as a
	reconstruction that refuses resume: with TransactionBoundaryError, as atomic:'s does; after
	both, no transaction is active."
	self skip: 'needs WS-T3.1 (ADR-020 S)'.
	cell := self newCell: #before.
	committed := Transaction atomicNested: [
		cell at: 1 put: #committed.
		Transaction isActive ].
	self assert: committed.
	self assert: #committed equals: (cell at: 1).
	aborted := [ Transaction atomicNested: [
			cell at: 1 put: #aborted.
			ConformanceLayerFailure new signal: 'outside a transaction' ] ]
		on: ConformanceLayerFailure
		do: [ :e |
			| resumed |
			resumed := [ e resume: 5. #resumed ]
				on: TransactionBoundaryError
				do: [ :refusal | refusal return: #refused ].
			e return: { e messageText. resumed } ].
	self assert: { 'outside a transaction'. #refused } equals: aborted.
	self assert: #committed equals: (cell at: 1).
	self deny: Transaction isActive
]
