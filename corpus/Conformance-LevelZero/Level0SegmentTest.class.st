"Broader Level 0's segments as the stage-8 gate checks them beside the matrix (spec §23.1–23.6,
§24.4, §35 item 19; ADR-028 B, C, G.1, I.1, K.5, N.3), no rows: every test runs only under manytalk
--level0=broad (requireBroadLevelZero; without it each skips, saying so) and under both executors.
One test per leg:

- the tracking (C.1, C.2): an owned store — an instance variable, an outer temporary in a heap
  context, a var cell, an Array's slot, a byte object's unit — made in place in a segment under the
  undo log and undone by the segment's recovery, so that the re-executed store leaves the
  reference execution's value, never the store made twice; a shared read and write recorded and
  released; a store into the segment's own allocation taking no undo entry;
- the mask of a cleanup (ADR-003's amendment of slice WS-EN; B.2): a recovery inside the cleanup of
  an ensure: whose protected block completed in the segment leaves no mask behind;
- G.1's safety list (§24.4; K.5's §35 item 19): a segment performs no irrevocable effect (the
  Transcript's output only after the release), publishes no exception (a ZeroDivide signalled after
  the release, its handler seeing the released state), exposes no context (thisContext a barrier),
  never reads a torn view (another process commits two cells in one transaction while a segment
  reads both: never one before and one after the commit) and never bypasses authority (a grant
  taking effect before the release fails it, and the re-executed store meets the barrier's
  OwnershipError at its position);
- the barriers of I.1 under broad: a store into a materialised frame's temporary and a block's
  creation each resolving the chain first (C.1's two store paths, on which recovery relies), a
  recovery then finding the frame's Context as it was; entering SharedRegion allocateDuring: with a
  chain open (C.2's shared-region leg); basicResize in a segment (B.5: TxClass Forbidden, a
  barrier that runs in the Level0 mode); and B.4's bound, a full chain log making the access a
  barrier.

A segment's callee here is Level0Fixture slowPure: (accepted) or Level0Kernels sumTo:thenDatumOf:
over an ordinary object of the issuing process's own (a guard drops it, so the observation recovers
the segment — D.1 step 2). Each body is class-side and runs in a task named for its role (Level0Case
>> run:as:); the issuing frame creates no block — blocks a leg needs are made by another method
before the region —, so that the frame stays unmaterialised and its temporaries are the rewind
point's (C.1); where a leg needs a handler, the callee's result goes into the protected block's own
temporary, never into one of the method's heap Context, a store that would resolve the chain at once
(slice WS-L2.1's finding 9). A leg asserts its order on its role's region (passesOf:) and the
session's counts as growth only, the harness's own sends opening chains too. Written by WS-D9.1 as
skeletons (ADR-028 N.3); WS-D9.2 filled them against the mechanism as built and removed the lines
(N.2): the drop legs' callee (Level0Fixture's sumTo:thenDatumOf: is no candidate under ADR-022
H.2's cost hint), a ByteBuffer for the byte leg, the lender as the storage's principal, the full
log's counts read inside its region, and the torn-view leg's assertion (second >= first: two reads
outside a transaction are two ordinary events). Slice WS-K21 looks for the block creation's
resolution after the region's first issue (Level0Case >> passesAfterTheIssueIn:)."
Class {
	#name : #Level0SegmentTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #fixtures }
Level0SegmentTest class >> counterBlocks [
	"Two blocks over one outer temporary of this method's heap context — an increment and a reader —,
	made here so that the frame that later runs the increment in a segment creates no block."
	| var count |
	count := 0.
	^ Array with: [ count := count + 1 ] with: [ count ]
]

{ #category : #fixtures }
Level0SegmentTest class >> cellBlocks [
	"An increment and a reader over a var cell captured in a re-executed inlined block (ADR-012: a
	cell per iteration), made here for the same reason as counterBlocks."
	| var blocks |
	1 to: 1 do: [ :i |
		| var cell |
		cell := 0.
		blocks := Array with: [ cell := cell + 1 ] with: [ cell ] ].
	^ blocks
]

{ #category : #fixtures }
Level0SegmentTest class >> cleanupBlocksNoting: aSymbol [
	"A protected block and its cleanup, which increment one outer temporary, and a reader. The cleanup
	then notes aSymbol, a barrier. Made here so that the frame that runs them creates no block."
	| var count |
	count := 0.
	^ Array
		with: [ count := count + 1 ]
		with: [ count := count + 1. Level0Case note: aSymbol ]
		with: [ count ]
]

{ #category : #fixtures }
Level0SegmentTest class >> marker [
	"A Transcript marker fresh at every run, so that an earlier run's output cannot satisfy a reading:
	an object ID is never reused (§2.1), where an identity hash may repeat."
	^ 'segment-' , (Array new: 1) objectId printString
]

{ #category : #bodies }
Level0SegmentTest class >> ownedStoreAs: aRole [
	"An instance variable of an ordinary object of the process's own, incremented in segment 1, whose
	callee a guard drops: the recovery undoes the store, the send runs inline and the increment again
	— the datum 1, where a store left in place would leave 2. Answers the datum."
	| fixture guard ending f total |
	fixture := Level0Fixture datum: 0.
	guard := Level0Fixture datum: 1.
	ending := self begin: aRole.
	f := Level0Kernels sumTo: 500 thenDatumOf: guard.
	fixture datum: fixture datum + 1.
	total := f + 0.
	self end: ending.
	^ total = 125251 ifTrue: [ fixture datum ] ifFalse: [ total ]
]

{ #category : #bodies }
Level0SegmentTest class >> cleanupIn: aLog as: aRole [
	"In segment 1, whose callee a guard drops, a protected block completes and its cleanup meets a
	barrier: the recovery drops the ensure: activation while it masks the cancellation, and the send
	and the ensure: run again. aLog's second and third elements receive the total and the count, the
	fourth is set only if the request the process then makes through the first is not delivered."
	| blocks guard ending f total |
	blocks := self cleanupBlocksNoting: #inTheCleanup18.
	guard := Level0Fixture datum: 1.
	ending := self begin: aRole.
	f := Level0Kernels sumTo: 500 thenDatumOf: guard.
	(blocks at: 1) ensure: (blocks at: 2).
	total := f + 0.
	self end: ending.
	aLog at: 2 put: total.
	aLog at: 3 put: (blocks at: 3) value.
	[ (aLog at: 1) isNil ] whileTrue: [ Processor yield ].
	(aLog at: 1) cancel.
	Processor yield.
	aLog at: 4 put: #late
]

{ #category : #bodies }
Level0SegmentTest class >> outerTemporaryAs: aRole [
	"An outer temporary of an older heap context, incremented by a block in segment 1 (a store of
	StoreOuterTemporary, logged), undone by the recovery and made again: answers the count, 1."
	| blocks guard ending f total |
	blocks := self counterBlocks.
	guard := Level0Fixture datum: 1.
	ending := self begin: aRole.
	f := Level0Kernels sumTo: 500 thenDatumOf: guard.
	(blocks at: 1) value.
	total := f + 0.
	self end: ending.
	^ total = 125251 ifTrue: [ (blocks at: 2) value ] ifFalse: [ total ]
]

{ #category : #bodies }
Level0SegmentTest class >> varCellAs: aRole [
	"A var cell incremented by its block in segment 1, undone by the recovery and made again: answers
	the cell's contents, 1."
	| blocks guard ending f total |
	blocks := self cellBlocks.
	guard := Level0Fixture datum: 1.
	ending := self begin: aRole.
	f := Level0Kernels sumTo: 500 thenDatumOf: guard.
	(blocks at: 1) value.
	total := f + 0.
	self end: ending.
	^ total = 125251 ifTrue: [ (blocks at: 2) value ] ifFalse: [ total ]
]

{ #category : #bodies }
Level0SegmentTest class >> arraySlotAs: aRole [
	"A slot of an Array the process made before the chain, incremented in segment 1 (at:put:, a
	ManagedReadWrite primitive whose TxClass is Transactional: its fun_in_attempt column, logged),
	undone by the recovery and made again: answers the slot, 1."
	| array guard ending f total |
	array := Array new: 4.
	1 to: 4 do: [ :i | array at: i put: 0 ].
	guard := Level0Fixture datum: 1.
	ending := self begin: aRole.
	f := Level0Kernels sumTo: 500 thenDatumOf: guard.
	array at: 2 put: (array at: 2) + 1.
	total := f + 0.
	self end: ending.
	^ total = 125251 ifTrue: [ array at: 2 ] ifFalse: [ total ]
]

{ #category : #bodies }
Level0SegmentTest class >> byteUnitAs: aRole [
	"A byte of a ByteBuffer the process made before the chain (mutable bytes: a ByteArray is a
	value), incremented in segment 1 — the undo log's unit is the byte object's 64-bit unit,
	restored whole (C.3) —, undone by the recovery and made again: answers { the byte. its
	neighbour. the total }, #(1 7 125251) as a read-only Array."
	| bytes guard ending f total |
	bytes := ByteBuffer new: 16.
	bytes at: 4 put: 7.
	guard := Level0Fixture datum: 1.
	ending := self begin: aRole.
	f := Level0Kernels sumTo: 500 thenDatumOf: guard.
	bytes at: 3 put: (bytes at: 3) + 1.
	total := f + 0.
	self end: ending.
	^ (Array with: (bytes at: 3) with: (bytes at: 4) with: total) asReadOnlyCopy
]

{ #category : #bodies }
Level0SegmentTest class >> sharedAccess: aCell as: aRole [
	"Segment 1 reads the shared cell and writes it incremented (C.2: a Tx::read entry and a
	buffered write), the callee accepted and the segment released at the observation, no other
	process interfering: answers { f. the cell }, #(1 1)."
	| ending f v total |
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	v := aCell at: 1.
	aCell at: 1 put: v + 1.
	total := f + 0.
	self end: ending.
	^ (Array with: total with: (aCell at: 1)) asReadOnlyCopy
]

{ #category : #bodies }
Level0SegmentTest class >> freshAllocationAs: aRole [
	"Segment 1 fills an Array it allocated itself: an object of the innermost layer's label, which a
	recovery would take away with the label, so its stores take no undo entry (C.1). Answers the
	sum of its slots and f, 2080 + 1."
	| ending f fresh total |
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	fresh := Array new: 64.
	1 to: 64 do: [ :i | fresh at: i put: i ].
	total := f + (fresh inject: 0 into: [ :sum :each | sum + each ]).
	self end: ending.
	^ total
]

{ #category : #bodies }
Level0SegmentTest class >> irrevocableEffect: aMarker on: aCell as: aRole [
	"Segment 1 writes the shared cell, then shows aMarker on the Transcript — an irrevocable effect,
	a barrier (I.2): the chain is released first and the output made once, at its position."
	| ending f total |
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	aCell at: 1 put: 9.
	Transcript show: aMarker; cr.
	total := f + 0.
	self end: ending.
	^ total
]

{ #category : #bodies }
Level0SegmentTest class >> watchTranscriptFor: aMarker starting: aStart noting: aNote [
	"The watcher of the irrevocable-effect leg: it notes aStart, which the script orders after the
	owner's #level0Validated — for the owner's role, where the owner is held, the chain resolving and
	nothing released; not Checkpoint await: of a Level 0 name, which any process's resolution
	arrives at under --level0=broad —, reads whether the Transcript shows aMarker, notes aNote and
	answers the reading."
	| shown |
	Checkpoint reach: aStart.
	shown := Transcript contents includesSubstring: aMarker.
	Checkpoint reach: aNote.
	^ shown
]

{ #category : #bodies }
Level0SegmentTest class >> exceptionOn: aCell as: aRole [
	"Segment 1 writes the shared cell, then divides by zero: the signal resolves the chain first —
	the write released — and the handler, made before the chain, reads the released value. Answers
	{ the handler's reading. the cell }. The callee's result goes into a temporary of the protected
	block's own frame, never into one of the method's heap Context — a deferred result stored there
	is a barrier that would resolve the chain before the write (slice WS-L2.1's finding 9)."
	| ending var seen |
	ending := self begin: aRole.
	[ | f |
	  f := Level0Fixture slowPure: 1.
	  aCell at: 1 put: 5.
	  1 / 0 ] on: ZeroDivide do: [ :error |
		seen := aCell at: 1.
		error return: nil ].
	self end: ending.
	^ (Array with: seen with: (aCell at: 1)) asReadOnlyCopy
]

{ #category : #bodies }
Level0SegmentTest class >> contextAs: aRole [
	"Segment 1 reads thisContext — a reflective read of the running frame, a barrier: the chain is
	resolved before the context exists, so no live context of a provisional state is ever exposed.
	Answers the context's method selector."
	| ending f context total |
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	context := thisContext.
	total := f + 0.
	self end: ending.
	^ total = 1 ifTrue: [ context method selector ] ifFalse: [ total ]
]

{ #category : #bodies }
Level0SegmentTest class >> readPair: first and: second into: aSink as: aRole [
	"Segment 1 writes aSink — the chain's first buffered write, so that the reads after it are
	validated at the release (D.3 step 2) — and then reads two shared cells another process commits
	together, first and then second; answers both readings and f as a read-only Array."
	| ending f a b total |
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	aSink at: 1 put: f.
	a := first at: 1.
	b := second at: 1.
	total := f + 0.
	self end: ending.
	^ (Array with: a with: b with: total) asReadOnlyCopy
]

{ #category : #bodies }
Level0SegmentTest class >> commitPairs: first and: second times: anInteger [
	"The committer of the torn-view leg: anInteger transactions, each writing the same new value into
	both cells at once. Answers #committed."
	1 to: anInteger do: [ :i |
		Transaction atomic: [
			first at: 1 put: i.
			second at: 1 put: i ] ].
	^ #committed
]

{ #category : #bodies }
Level0SegmentTest class >> materialisedTemporaryAs: aRole [
	"The issuing frame made a block before the chain, so it is materialised and its temporaries live
	in its heap Context; segment 1's store into one of them is a barrier (C.1: write_temp logs
	nothing), which resolves the chain first. Answers { the stored temporary. the block's reading }."
	| ending reader var kept f |
	kept := 1.
	reader := [ kept ].
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	kept := f + 1.
	self end: ending.
	^ (Array with: kept with: reader value) asReadOnlyCopy
]

{ #category : #bodies }
Level0SegmentTest class >> blockCreationAs: aRole [
	"Segment 1 creates a block, which materialises the frame: a barrier under broad (I.1 row 11,
	every CreateBlock), the chain resolved before the block exists. Answers the block's value, 2."
	| ending f block |
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	block := [ 1 + 1 ].
	self end: ending.
	^ f = 1 ifTrue: [ block value ] ifFalse: [ f ]
]

{ #category : #bodies }
Level0SegmentTest class >> sharedRegionAs: aRole [
	"Segment 1 enters SharedRegion allocateDuring: — allocationDomainSelect, an Authority primitive
	and a barrier (C.2): the chain is released before the region's first allocation, and no attempt
	is issued inside it (candidacy refuses a process with an allocation domain selected). Answers
	the value allocated in the region, 3."
	| region ending f answer |
	region := SharedRegion create.
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	answer := region allocateDuring: [ (Level0Fixture slowPure: 2) + f ].
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0SegmentTest class >> resizeAs: aRole [
	"Segment 1 resizes an OrderedCollection's storage past its capacity — basicResize, a
	ManagedReadWrite primitive of TxClass Forbidden, since no undo entry can restore a resize (B.5;
	the review's finding 4): a barrier, the chain resolved first and the resize run in the Level0
	mode. Answers the collection's size, 64."
	| ending f collection |
	collection := OrderedCollection new.
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	1 to: 64 do: [ :i | collection add: i ].
	self end: ending.
	^ f = 1 ifTrue: [ collection size ] ifFalse: [ f ]
]

{ #category : #bodies }
Level0SegmentTest class >> fullLogAs: aRole [
	"Segment 1 stores into 5000 distinct slots of an Array the process made before the chain: each
	first store takes an undo entry, so the chain's logs reach LEVEL0_CHAIN_ENTRIES (4096; B.4) and
	the next access is a barrier — the chain released, the rest of the loop run in the Level0 mode as
	ordinary execution. The counts are read inside the region, around the chain, so that no other
	chain of the process (the harness's own sends) counts among them. Answers { the sum of the slots
	and f, 12502500 + 1. the stores the region logged. the segments it released }."
	| array ending before f total after |
	array := Array new: 5000.
	ending := self begin: aRole.
	before := RuntimeDiagnostics levelZero.
	f := Level0Fixture slowPure: 1.
	1 to: 5000 do: [ :i | array at: i put: i ].
	total := f + (array inject: 0 into: [ :sum :each | sum + each ]).
	after := RuntimeDiagnostics levelZero.
	self end: ending.
	^ (Array
		with: total
		with: (after at: 25) - (before at: 25)
		with: (after at: 17) - (before at: 17)) asReadOnlyCopy
]

{ #category : #running }
Level0SegmentTest >> deltasOf: aSelector as: aRole answering: anObject [
	"Run the body aSelector as aRole under broad, assert that it answered anObject (an Array's
	contents for a read-only Array) and that its region opened a segment, and answer the record before
	and after as { before. after }."
	| before answer after |
	self requireBroadLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	answer := self run: aSelector as: aRole.
	after := RuntimeDiagnostics levelZero.
	self assert: anObject equals: (answer isArray ifTrue: [ answer asArray ] ifFalse: [ answer ]).
	self assert: (self passesOf: aRole) includes: #level0Issued.
	self assert: (self delta: #segments from: before to: after) >= 1.
	^ Array with: before with: after
]

{ #category : #running }
Level0SegmentTest >> assertRecoveredByDrop: records in: aRole [
	"The leg's segment was recovered after its callee's drop — in the role's region a drop, then
	the recovery and the rewind to the send, in that order (WS-L2.1's finding 2: the region's
	passes, never the session's occurrences) — and the store it made was logged. The counts are
	the session's, so they are asserted to have grown, never by how much: the harness's own sends
	(begin:'s concatenations) may open and recover chains of their own."
	| before after passes |
	before := records at: 1.
	after := records at: 2.
	passes := self passesOf: aRole.
	self assert: #level0Dropped before: #level0Recovered in: passes.
	self assert: #level0Recovered before: #level0Rewound in: passes.
	self assert: (self delta: #storesLogged from: before to: after) >= 1.
	self assert: (self delta: #recoveredByDrop from: before to: after) >= 1.
	self assert: (self delta: #rewinds from: before to: after) >= 1
]

{ #category : #running }
Level0SegmentTest >> assert: aCollection includes: anObject [
	"Fail unless aCollection holds anObject."
	self assert: (aCollection includes: anObject) description: anObject printString , ' in ' , aCollection printString
]

{ #category : #tests }
Level0SegmentTest >> testAnInstanceVariableStoreIsUndoneByARecovery [
	"C.1 (§23.3, §23.6 step 2): an instance variable of an ordinary object of the process's own,
	incremented in a segment whose callee a guard drops, is restored by the recovery's replay of the
	undo log, and the re-executed increment leaves 1 — the reference execution's —, never 2."
	self requireBroadLevelZero.
	self assertRecoveredByDrop: (self deltasOf: #ownedStoreAs: as: 'seg01' answering: 1) in: 'seg01'
]

{ #category : #tests }
Level0SegmentTest >> testAnOuterTemporaryStoreIsUndoneByARecovery [
	"C.1: an outer temporary of an older heap context, which a block increments in the segment
	(StoreOuterTemporary, rt_set_owned_slot), is restored by the recovery: 1, never 2."
	self requireBroadLevelZero.
	self assertRecoveredByDrop: (self deltasOf: #outerTemporaryAs: as: 'seg02' answering: 1) in: 'seg02'
]

{ #category : #tests }
Level0SegmentTest >> testARecoveryInACleanupLeavesNoMask [
	"B.2, §8.4: an ensure: whose protected block completed in the segment masks the cancellation
	until its activation leaves. The recovery that drops the activation inside its cleanup releases
	the mask with it, and the re-executed one releases its own: the count is 2, never 4, and a
	request made afterwards is delivered at the next send."
	| log before task outcome after |
	self requireBroadLevelZero.
	self forgetPredictions.
	log := SharedStorage size: 4 initial: nil.
	before := RuntimeDiagnostics levelZero.
	task := Task execute: [ Level0SegmentTest cleanupIn: log as: 'seg18' ].
	log at: 1 put: task cancellation.
	outcome := task observation awaitOutcome.
	after := RuntimeDiagnostics levelZero.
	self assert: outcome isCancelled.
	self assert: 125251 equals: (log at: 2).
	self assert: 2 equals: (log at: 3).
	self assert: (log at: 4) isNil.
	self assertRecoveredByDrop: (Array with: before with: after) in: 'seg18'.
	self assert: 1 equals: ((self passesOf: 'seg18') occurrencesOf: #inTheCleanup18)
]

{ #category : #tests }
Level0SegmentTest >> testAVarCellStoreIsUndoneByARecovery [
	"C.1: a var cell (ADR-012) incremented by its block in the segment is restored by the recovery:
	1, never 2."
	self requireBroadLevelZero.
	self assertRecoveredByDrop: (self deltasOf: #varCellAs: as: 'seg03' answering: 1) in: 'seg03'
]

{ #category : #tests }
Level0SegmentTest >> testAnArraySlotStoreIsUndoneByARecovery [
	"C.1, B.5: an Array's slot written by at:put: — a ManagedReadWrite primitive through its
	fun_in_attempt column — is restored by the recovery: 1, never 2."
	self requireBroadLevelZero.
	self assertRecoveredByDrop: (self deltasOf: #arraySlotAs: as: 'seg04' answering: 1) in: 'seg04'
]

{ #category : #tests }
Level0SegmentTest >> testAByteObjectsUnitIsUndoneByARecovery [
	"C.1, C.3: a byte of a ByteBuffer written in the segment is restored with its 64-bit unit by the
	recovery — the byte 1 after the re-execution, its neighbour's 7 untouched by the replay."
	self requireBroadLevelZero.
	self assertRecoveredByDrop: (self deltasOf: #byteUnitAs: as: 'seg05' answering: #(1 7 125251) asArray) in: 'seg05'
]

{ #category : #tests }
Level0SegmentTest >> testASharedReadAndWriteAreRecordedAndReleased [
	| cell records before after |
	"C.2, D.3 (§3.4.1's fourth row): a segment's read of a shared cell is recorded through Tx::read
	and its write buffered, and with no interference the segment is released at the observation —
	the counters' sharedReads, sharedWrites, writesReleased and released grow, and the cell holds
	the released write."
	self requireBroadLevelZero.
	self forgetPredictions.
	cell := SharedStorage size: 1 initial: 0.
	before := RuntimeDiagnostics levelZero.
	records := (Task execute: [ Level0SegmentTest sharedAccess: cell as: 'seg06' ]) observation value.
	after := RuntimeDiagnostics levelZero.
	self assert: #(1 1) asArray equals: records asArray.
	self assert: 1 equals: (cell at: 1).
	#(#sharedReads #sharedWrites #writesReleased #released) do: [ :field |
		self assert: (self delta: field from: before to: after) >= 1 description: field printString ]
]

{ #category : #tests }
Level0SegmentTest >> testAStoreIntoTheSegmentsOwnAllocationTakesNoEntry [
	| records |
	"C.1 (ADR-020 B.2's ownership inside layers): 64 stores into an Array the segment allocated take
	no undo entry — a recovery would take the object away with the layer's label —, so storesLogged
	does not grow; the segment is released and the sum is the reference execution's."
	self requireBroadLevelZero.
	records := self deltasOf: #freshAllocationAs: as: 'seg07' answering: 2081.
	self assert: 0 equals: (self delta: #storesLogged from: (records at: 1) to: (records at: 2)).
	self assert: (self delta: #released from: (records at: 1) to: (records at: 2)) >= 1
]

{ #category : #tests }
Level0SegmentTest >> testASegmentPerformsNoIrrevocableEffect [
	| cell marker before script var shown var answer after |
	"G.1 safety (§24.4, §22.6; I.1 row 7, I.2): a Transcript write in a segment is an irrevocable
	effect, a barrier — the chain is released first and the output made once, at its position.
	While the owner is held at #level0Validated, after the barrier began the resolution and before
	any release, a watcher reads the Transcript: the marker is not there yet; afterwards it is, once."
	self requireBroadLevelZero.
	self forgetPredictions.
	cell := SharedStorage size: 1 initial: 0.
	marker := Level0SegmentTest marker.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #effectAfterRelease.
	script checkpoint: #level0Validated for: 'seg08' occurrence: 1.
	script checkpoint: #watch08.
	script order: #level0Validated before: #watch08.
	script checkpoint: #transcriptRead08.
	script order: #transcriptRead08 before: #level0Validated.
	self runSchedule: script during: [
		| watcher task |
		watcher := Task execute: [ Level0SegmentTest watchTranscriptFor: marker starting: #watch08 noting: #transcriptRead08 ].
		task := Task execute: [ Level0SegmentTest irrevocableEffect: marker on: cell as: 'seg08' ].
		answer := task observation value.
		shown := watcher observation value ].
	after := RuntimeDiagnostics levelZero.
	Transcript flush.
	self assert: 1 equals: answer.
	self deny: shown.
	self assert: 9 equals: (cell at: 1).
	self assert: (Transcript contents includesSubstring: marker).
	self assert: (self delta: #released from: before to: after) >= 1
]

{ #category : #tests }
Level0SegmentTest >> testASegmentPublishesNoException [
	| cell before answer after |
	"G.1 safety (§24.4, §25.4; I.1 row 9; D.4: language exceptions are not speculation failures): a
	ZeroDivide in a segment is a barrier — the chain released first, the exception signalled at its
	position afterwards —, so its handler sees the released state, 5, and no recovery is caused by
	it."
	self requireBroadLevelZero.
	self forgetPredictions.
	cell := SharedStorage size: 1 initial: 0.
	before := RuntimeDiagnostics levelZero.
	answer := (Task execute: [ Level0SegmentTest exceptionOn: cell as: 'seg09' ]) observation value.
	after := RuntimeDiagnostics levelZero.
	self assert: #(5 5) asArray equals: answer asArray.
	self assert: ((self passesOf: 'seg09') includes: #level0Published).
	self deny: ((self passesOf: 'seg09') includes: #level0Recovered).
	self assert: (self delta: #released from: before to: after) >= 1
]

{ #category : #tests }
Level0SegmentTest >> testASegmentExposesNoContext [
	| records |
	"G.1 safety (§24.4: no live invalid context; I.1 row 8): thisContext in a segment is a barrier —
	the chain resolved before the context is read, so the context a program sees is never one of a
	provisional state —, and the method's selector is the body's."
	self requireBroadLevelZero.
	records := self deltasOf: #contextAs: as: 'seg10' answering: #contextAs:.
	self assert: (self delta: #released from: (records at: 1) to: (records at: 2)) >= 1
]

{ #category : #tests }
Level0SegmentTest >> testASegmentNeverReadsATornView [
	| first second sink committer readings |
	"G.1 safety (§24.2 item 1, §24.4; C.2: the read version and its extension, TL2's opacity): while
	another process commits 200 transactions that each write one value i into two cells, segments
	that buffered a write first read both cells, first and then second. A segment's view is one
	committed state — a read whose version passed the read version extends the view only when the
	earlier reads still hold, else the chain resolves first, and a release validates the reads made
	after the chain's first buffered write —, so no reading ever combines a later commit's first
	cell with an earlier commit's second: second >= first in every reading, both executors, every
	seed, whether the segment was released or recovered and re-executed. Equal readings are not
	required: outside a transaction two reads are two ordinary events, between which the reference
	execution may place a commit too (§21.3; a resolution between them makes the second an ordinary
	read at its position). Where a released segment's reads stand in the projection — at its
	release, each the latest write there — is the trace check's (K.2: tools/level0_diff.py trace)."
	self requireBroadLevelZero.
	self forgetPredictions.
	first := SharedStorage size: 1 initial: 0.
	second := SharedStorage size: 1 initial: 0.
	sink := SharedStorage size: 1 initial: 0.
	committer := Task execute: [ Level0SegmentTest commitPairs: first and: second times: 200 ].
	readings := (1 to: 20) collect: [ :i |
		(Task execute: [ Level0SegmentTest readPair: first and: second into: sink as: 'seg11' ]) observation value ].
	self assert: #committed equals: committer observation value.
	readings do: [ :each |
		self assert: (each at: 2) >= (each at: 1) description: 'a torn view: ' , each printString.
		self assert: 1 equals: (each at: 3) ].
	self assert: 200 equals: (first at: 1).
	self assert: 200 equals: (second at: 1)
]

{ #category : #tests }
Level0SegmentTest >> testASegmentNeverBypassesAuthority [
	| control cell before script var outcome after |
	"G.1 safety (§24.4, §4.15.6; D.3 step 1, E.2's third bullet): a segment's buffered write of a
	shared cell was checked under the process's authority at its store; while the owner is held at
	#level0Validated the test process — the storage's principal, whose control lends it — lends the
	cell exclusively to a child of its own, a grant that takes effect before the release. The
	release fails on the changed authority, the segment is recovered (cause authority) and its store
	re-executed at its position, where the barrier answers as the reference execution does after
	the grant: OwnershipError, which the body's handler answers. The cell keeps the borrower's
	write."
	self requireBroadLevelZero.
	self forgetPredictions.
	control := SharedStorage managedSize: 1 initial: 0.
	cell := control readWrite.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #grantBeforeRelease.
	script checkpoint: #level0Validated for: 'seg12' occurrence: 1.
	script checkpoint: #lend12.
	script order: #level0Validated before: #lend12.
	script checkpoint: #granted12.
	script order: #granted12 before: #level0Validated.
	script checkpoint: #level0Recovered for: 'seg12' occurrence: 1.
	script checkpoint: #denied12.
	script checkpoint: #released12.
	script order: #level0Recovered before: #denied12.
	script order: #denied12 before: #released12.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ Level0SegmentTest guardedStore: cell as: 'seg12' ].
		Checkpoint reach: #lend12.
		TaskScope run: [ :scope |
			scope
				fork: [ Level0SegmentTest borrowerWrites: cell noting: #granted12 until: #released12 ]
				under: (BorrowRequest exclusive: control footprint) ].
		outcome := task observation value ].
	after := RuntimeDiagnostics levelZero.
	self assert: #ownershipError equals: outcome.
	self assert: 42 equals: (cell at: 1).
	self assert: #level0Validated before: #level0Recovered in: (self passesOf: 'seg12').
	self assert: (self delta: #recoveredByAuthority from: before to: after) >= 1
]

{ #category : #tests }
Level0SegmentTest >> testAStoreIntoAMaterialisedFramesTemporaryResolvesTheChainFirst [
	| records passes |
	"I.1 row 10's materialised-frame store (C.1; ADR-022 E row 10): the issuing frame made a block
	before the chain, so its temporaries live in its heap Context, which write_temp does not log; a
	store into one of them in a segment resolves the chain first (#level0Resolving before the
	region's end, the segment released) and the frame's Context holds the stored value afterwards, as
	the block reads it — the Context as it was plus the ordinary store, never a recovered state."
	self requireBroadLevelZero.
	records := self deltasOf: #materialisedTemporaryAs: as: 'seg13' answering: #(2 2) asArray.
	passes := self passesOf: 'seg13'.
	self assert: #level0Issued before: #level0Resolving in: passes.
	self assert: (self delta: #released from: (records at: 1) to: (records at: 2)) >= 1
]

{ #category : #tests }
Level0SegmentTest >> testABlocksCreationResolvesTheChainFirst [
	| records passes |
	"I.1 row 11 under broad (C.1): every CreateBlock in a segment is a barrier — creating a block
	materialises the frame, whose temporaries a recovery could not restore —, so the chain is
	resolved before the block exists and no frame is materialised while a chain is open. The
	resolution is looked for after the region's first issue, where an abandoned slot from before
	the region may pass #level0Resolving first (Level0Case >> passesAfterTheIssueIn:, ADR-022
	C.7, C.8; slice WS-K21)."
	self requireBroadLevelZero.
	records := self deltasOf: #blockCreationAs: as: 'seg14' answering: 2.
	passes := self passesOf: 'seg14'.
	self assert: ((self passesAfterTheIssueIn: passes) includes: #level0Resolving).
	self assert: (self delta: #released from: (records at: 1) to: (records at: 2)) >= 1
]

{ #category : #tests }
Level0SegmentTest >> testASharedRegionAllocationEndsTheChain [
	| records passes |
	"C.2's shared-region leg (the review's finding 2), both executors: entering SharedRegion
	allocateDuring: with a chain open resolves it first — the release before the region's first
	allocation — and no attempt is issued inside it, so no chain ever allocates in a shared tag: the
	region's pure send runs inline (one issue in the region, the one before allocateDuring:)."
	self requireBroadLevelZero.
	records := self deltasOf: #sharedRegionAs: as: 'seg15' answering: 3.
	passes := self passesOf: 'seg15'.
	self assert: 1 equals: (passes count: [ :each | each == #level0Issued ]).
	self assert: (self delta: #released from: (records at: 1) to: (records at: 2)) >= 1
]

{ #category : #tests }
Level0SegmentTest >> testAResizeInASegmentResolvesTheChainFirst [
	| records |
	"B.5's refusals as barriers (the review's finding 4): an OrderedCollection growing past its
	capacity in a segment resizes its storage with basicResize, TxClass Forbidden — no undo entry can
	restore a resize —, a barrier: the chain is resolved first and the resize runs in the Level0 mode,
	the program never meeting a TransactionEffectError outside a transaction; the collection holds
	its 64 elements."
	self requireBroadLevelZero.
	records := self deltasOf: #resizeAs: as: 'seg16' answering: 64.
	self assert: (self delta: #released from: (records at: 1) to: (records at: 2)) >= 1
]

{ #category : #tests }
Level0SegmentTest >> testAFullChainLogMakesTheAccessABarrier [
	| answer passes |
	"B.4's bound (§23.7.7): a segment that stores into 5000 distinct slots of an older Array fills
	the chain's logs — LEVEL0_CHAIN_ENTRIES, 4096 entries across the three — and the next access is a
	barrier: the chain is resolved and its segment released before that store, which then runs in
	the Level0 mode as ordinary execution with the rest of the loop. Never a failure or a wait of
	the program: the sum is the reference execution's, the region logged at most 4096 stores (and
	some), released its segment and recovered none."
	self requireBroadLevelZero.
	self forgetPredictions.
	answer := (self run: #fullLogAs: as: 'seg17') asArray.
	passes := self passesOf: 'seg17'.
	self assert: 12502501 equals: (answer at: 1).
	self assert: ((answer at: 2) between: 1 and: 4096) description: 'stores logged: ' , (answer at: 2) printString.
	self assert: (answer at: 3) >= 1.
	self assert: #level0Issued before: #level0Published in: passes.
	self deny: (passes includes: #level0Recovered)
]

{ #category : #bodies }
Level0SegmentTest class >> guardedStore: aCell as: aRole [
	"The authority leg's owner: segment 1 writes aCell, buffered under the process's authority at
	the store. When the release fails on the grant the test process made meanwhile, the store
	re-executes at its position and meets OwnershipError, which the handler — made before the chain —
	answers as #ownershipError after noting #denied12, which lets the borrower go. The callee's
	result goes into the protected block's own temporary (exceptionOn:as:'s reason)."
	| ending answer |
	ending := self begin: aRole.
	answer := [ | f |
	            f := Level0Fixture slowPure: 1.
	            aCell at: 1 put: 5.
	            f + 0 ] on: OwnershipError do: [ :error |
		Level0Case note: #denied12.
		error return: #ownershipError ].
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0SegmentTest class >> borrowerWrites: aCell noting: aNote until: aRelease [
	"The authority leg's borrower, a child forked under an exclusive borrow of aCell's storage —
	accepted at once, the grant taking effect while the owner is held at #level0Validated —: it
	writes 42, notes aNote, which releases the owner, then holds until aRelease may be passed —
	after the owner's re-executed store was refused —, so that the grant is still in effect when
	the store re-executes. Answers #child."
	aCell at: 1 put: 42.
	Checkpoint reach: aNote.
	Checkpoint reach: aRelease.
	^ #child
]
