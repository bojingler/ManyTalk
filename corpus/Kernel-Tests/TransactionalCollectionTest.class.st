"parallelCollect:, parallelDo: and the reductions inside a transaction (spec §20.1–20.10, §16.7,
§12.5, §4.22.9, §8.9; ADR-020 B.3–B.5, C.3, C.6, D, E, F.1, F.3, H, J.1, R.4; slice WS-F4.1): their
invocations run as members of a family — closed children, each with an attempt record of its
own in its own process, run one after another in M6a (every member the head: the window is
zero) — and the transaction's owner establishes their outcomes in logical order, merging a
success and discarding a failure or a cancellation, and folds the family into the transaction
when the operation ends, so that nothing a member did is published before the outer commit.

The legs: the answers, empty input and the serial order of the members; a later member reading
an earlier one's established write (the family's delta), and the parent reading after the
operation what its members wrote — a cell, an object of a shared region it allocated, written in
place by the fold — and writing it again, the commit publishing the parent's later write; a
member writing an object its predecessor allocated; a reduction's nodes established in
left-to-right postorder; nested operations folded into their member; a member re-executed after
its read went stale, with its name back at its entry value (ADR-020 K.2), and a doom — a stale
retained read of the parent — retrying the whole transaction (the trigger of R.5); a member that
re-executes itself, is doomed or is discarded with an atomicNested: layer open (T3.1's dropping
paths, with WS-F4.1), which MANYTALK_GC_STRESS holds to leaving nothing behind; the two legs of
E.5 — a failure with an accepted cancellation, which ends the owner, no handler asked (§8.9), and
an acceptance that outlives a conflict's retry —; and a plan that lends, whose grants
are transaction-local (WS-A10.2's). The callbacks are class-side methods, so that no
block sent to a boundary operation captures the test case; a scripted transaction runs in a task
named after its role, so that the test process stays free to write and release."
Class {
	#name : #TransactionalCollectionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #notes }
TransactionalCollectionTest class >> note: aString [
	"Arrive at the checkpoint named aString: a note that survives every rollback, a member's
	discard and a doom included."
	Checkpoint reach: aString asSymbol
]

{ #category : #callbacks }
TransactionalCollectionTest class >> nameAndNoteAt: anInteger [
	"A member at logical position anInteger notes its process's name at its entry, then names
	itself for its position (ADR-020 K.2)."
	self note: 'entryName C' , anInteger printString , ' ' , Processor activeProcess name printString.
	Processor activeProcess name: 'C' , anInteger printString
]

{ #category : #tasks }
TransactionalCollectionTest class >> reexecutionReading: aCell log: aLog [
	"In a task named 'ownerTC1': one member names itself, reads aCell and arrives at #c0ReadTC1,
	where the script holds it while the test writes aCell; it answers what it read without reading
	again, so its establishment finds the read stale and re-executes it. The task logs the
	transaction's answer."
	| answer |
	Processor activeProcess name: 'ownerTC1'.
	answer := Transaction atomic: [
		(#(0) parallelCollect: [ :i | | seen |
			TransactionalCollectionTest nameAndNoteAt: i.
			seen := aCell at: 1.
			Checkpoint reach: #c0ReadTC1.
			seen ]) first ].
	aLog at: 1 put: answer.
	^ #done
]

{ #category : #tasks }
TransactionalCollectionTest class >> doomBy: aTrigger log: aLog [
	"In a task named 'ownerTC2': the transaction reads aTrigger before its operation; C0 is held
	at #c0HeldTC2 while the test writes aTrigger; released, it reads aTrigger, whose version
	exceeds its read version, so its extension finds the parent's retained read stale and dooms
	the transaction (ADR-020 C.4, E.3; the trigger of R.5), which retries."
	| answer |
	Processor activeProcess name: 'ownerTC2'.
	answer := Transaction atomic: [
		TransactionalCollectionTest note: #attemptTC2.
		aTrigger at: 1.
		#(0 1) parallelCollect: [ :i |
			TransactionalCollectionTest nameAndNoteAt: i.
			i = 0 ifTrue: [ Checkpoint reach: #c0HeldTC2 ].
			aTrigger at: 1 ] ].
	aLog at: 1 put: (answer at: 1).
	aLog at: 2 put: (answer at: 2).
	^ #done
]

{ #category : #tasks }
TransactionalCollectionTest class >> layerOpenReading: aCell trigger: aTrigger doomed: aBoolean log: aLog [
	"In a task named 'ownerTC3': C0 reads aCell inside an atomicNested: layer and is held there at
	#inLayerTC3 while the test writes aCell — or aTrigger, which the transaction read before its
	operation, when aBoolean —; released, it reads it again inside the layer: its own read is stale
	and it re-executes itself (E.1–E.2), or the parent's is and the transaction is doomed and
	retries (E.3) — either way with the layer open, which goes with the member's record."
	| answer |
	Processor activeProcess name: 'ownerTC3'.
	answer := Transaction atomic: [
		TransactionalCollectionTest note: #attemptTC3.
		aTrigger at: 1.
		(#(0) parallelCollect: [ :i |
			TransactionalCollectionTest nameAndNoteAt: i.
			Transaction atomicNested: [ | fresh |
				fresh := Array new: 64.
				fresh at: 1 put: (aBoolean ifTrue: [ aTrigger at: 1 ] ifFalse: [ aCell at: 1 ]).
				Checkpoint reach: #inLayerTC3.
				aBoolean ifTrue: [ aTrigger at: 1 ] ifFalse: [ aCell at: 1 ] ] ]) first ].
	aLog at: 1 put: answer.
	^ #done
]

{ #category : #tasks }
TransactionalCollectionTest class >> mergedLayerReading: aCell log: aLog [
	"In a task named 'ownerTC4': C0 merges an atomicNested: layer that allocated and read aCell,
	then is held at #mergedTC4 while the test writes aCell; its establishment finds the read stale,
	and the owner discards its contribution — the merged layer's allocations with it — and
	re-executes it."
	| answer |
	Processor activeProcess name: 'ownerTC4'.
	answer := Transaction atomic: [
		(#(0) parallelCollect: [ :i | | kept |
			TransactionalCollectionTest nameAndNoteAt: i.
			kept := Transaction atomicNested: [ (Array new: 32) at: 1 put: (aCell at: 1); yourself ].
			Checkpoint reach: #mergedTC4.
			kept first ]) first ].
	aLog at: 1 put: answer.
	^ #done
]

{ #category : #callbacks }
TransactionalCollectionTest class >> failAt: anInteger [
	"E.5's callback: C0 names itself and fails — the script holds its candidate failure at
	#childCompleted —; C1 succeeds. Under a window of 0 (M6a) C1 never starts, the failure's
	derived decision settling it cancelled; under a wider one (M6b) it runs ahead as a candidate,
	and when it completes before C0's failure is established it keeps its own outcome (ADR-020
	E.4), which changes nothing the tests assert."
	TransactionalCollectionTest nameAndNoteAt: anInteger.
	anInteger = 0 ifTrue: [ Error signal: 'C0 fails' ].
	^ anInteger
]

{ #category : #tasks }
TransactionalCollectionTest class >> failureWithCancellationIn: aRole conflict: aConflict out: anOut log: aLog [
	"E.5's task (role aRole): inside Transaction atomic:, which reads aConflict and writes anOut — a
	writing commit, validated —, a collection whose C0 fails and is held with its candidate failure
	at #childCompleted while the test cancels the task, so that the join accepts the request as C
	before the failure is established. The CollectionFailure retains the cancellation (§8.9) and
	leaves the transaction: its handler, which would note that it ran — a note survives an abort —,
	is not asked. A cleanup on the way reads aConflict once more. The task would log the answer."
	| answer |
	Processor activeProcess name: aRole.
	answer := Transaction atomic: [
		TransactionalCollectionTest note: 'attempt ' , aRole.
		aConflict at: 1.
		anOut at: 1 put: #written.
		[ [ #(0 1) parallelCollect: [ :i | TransactionalCollectionTest failAt: i ] ]
			ensure: [ aConflict at: 1. TransactionalCollectionTest note: 'cleanedUp ' , aRole ] ]
			on: CollectionFailure
			do: [ :failure |
				TransactionalCollectionTest note: 'handled ' , aRole.
				failure return: #handled ] ].
	aLog at: 1 put: answer.
	TransactionalCollectionTest note: 'after ' , aRole.
	^ #done
]

{ #category : #notes }
TransactionalCollectionTest >> trace [
	"The checkpoint names passed since the test began or its script was installed, in pass order."
	^ RuntimeDiagnostics checkpointTrace
]

{ #category : #notes }
TransactionalCollectionTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed, by any process."
	^ self trace count: [ :each | each == aSymbol ]
]

{ #category : #notes }
TransactionalCollectionTest >> notesBeginningWith: aString [
	"The passed checkpoint names that begin with aString, in pass order, as an Array."
	^ (self trace select: [ :each | each beginsWith: aString ]) asArray
]

{ #category : #waiting }
TransactionalCollectionTest >> waitUntil: aString waitsOn: aKind [
	"Yield until the process named aString is parked on a wait of aKind — a member held at its own
	checkpoint, whichever members arrived elsewhere first (M6b's candidates run ahead)."
	1 to: 2000000 do: [ :i |
		(RuntimeDiagnostics processes anySatisfy: [ :row |
			(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ])
				ifTrue: [ ^ self ].
		Processor yield ].
	self fail: aString , ' never waited on ' , aKind
]

{ #category : #waiting }
TransactionalCollectionTest >> waitForMemberAt: anInteger in: aState [
	"Yield until RuntimeDiagnostics attempts lists the family member at position anInteger in the
	member state aState (ADR-020 N.1) — whatever its process's name, which the rollback of a
	discarded execution restores to its entry name — and answer its record."
	| var row |
	1 to: 2000000 do: [ :i |
		row := RuntimeDiagnostics attempts
			detect: [ :each | (each at: 12) = anInteger and: [ (each at: 14) == aState ] ]
			ifNone: [ nil ].
		row notNil ifTrue: [ ^ row ].
		Processor yield ].
	self fail: 'the member at ' , anInteger printString , ' never reached ' , aState printString
]

{ #category : #notes }
TransactionalCollectionTest >> indexOf: aSymbol occurrence: anInteger [
	"The position in the trace of the anInteger-th pass of aSymbol, or 0."
	| var seen |
	seen := 0.
	self trace doWithIndex: [ :each :index |
		each == aSymbol ifTrue: [
			seen := seen + 1.
			seen = anInteger ifTrue: [ ^ index ] ] ].
	^ 0
]

{ #category : #'tests - admission' }
TransactionalCollectionTest >> testTheOperationsAnswerAsOutsideATransaction [
	"ADR-020 H.1, H.4 (§11.4, §11.6, §12.3–12.4): inside a transaction parallelCollect: answers its
	results in input order, parallelDo: its receiver, a reduction its root's result — over an Array
	or an Interval —, each invocation a member established by the owner (one #childEstablished per
	position); empty input admits no family and answers as outside (§11.2)."
	| answers |
	answers := Transaction atomic: [
		{ #(1 2 3) parallelCollect: [ :x | x * 10 ].
		  #(1 2 3) parallelDo: [ :x | x ].
		  #(1 2 3 4 5) parallelReduceFixed: [ :a :b | a + b ] initial: 100.
		  (1 to: 4) parallelReduce: [ :a :b | a * b ] initial: 1.
		  #() parallelCollect: [ :x | x ].
		  #() parallelReduceFixed: [ :a :b | a + b ] initial: 7 } ].
	self assert: #(10 20 30) asArray equals: (answers at: 1) asArray.
	self assert: #(1 2 3) equals: (answers at: 2).
	self assert: 115 equals: (answers at: 3).
	self assert: 24 equals: (answers at: 4).
	self assert: #() asArray equals: (answers at: 5) asArray.
	self assert: 7 equals: (answers at: 6).
	self assert: 3 + 3 + 5 + 4 equals: (self arrivalsAt: #childEstablished).
	self assert: 0 equals: (self arrivalsAt: #childInvalidated)
]

{ #category : #'tests - admission' }
TransactionalCollectionTest >> testMembersRunOneAfterAnotherInLogicalOrder [
	"ADR-020 J.1, D.1, K.4 (M6a's window of zero, manytalk --speculation-window 0): a member starts
	only once its predecessor is established — the owner establishes, makes the next position
	ready and requests its driver —, so every member runs as the head, in enumeration order, under
	either executor. Under a wider window (M6b) a member may start ahead of its predecessor's
	establishment — testMembersRunAheadOfTheirTurn forces it —, and each is still established
	after its end, in logical order."
	| serial |
	serial := RuntimeDiagnostics speculationWindow = 0.
	Transaction atomic: [
		#(0 1 2) parallelDo: [ :i |
			TransactionalCollectionTest note: 'start ' , i printString.
			TransactionalCollectionTest note: 'end ' , i printString ] ].
	#(0 1) do: [ :i |
		| ended established started |
		ended := self indexOf: ('end ' , i printString) asSymbol occurrence: 1.
		established := self indexOf: #childEstablished occurrence: i + 1.
		started := self indexOf: ('start ' , (i + 1) printString) asSymbol occurrence: 1.
		self assert: (ended > 0 and: [ ended < established ]).
		serial ifTrue: [ self assert: established < started ] ].
	self assert: 3 equals: (self arrivalsAt: #childEstablished)
]

{ #category : #'tests - window' }
TransactionalCollectionTest >> testMembersRunAheadOfTheirTurn [
	"ADR-020 J.2, C.3, D.1, D.2, K.2 (M6b; slice WS-F4.2): under a window of at least 1 a member runs
	ahead of its predecessor's establishment as a candidate. C0 is held after its start until C1
	has ended: C1 ran ahead — its end comes before the first #childEstablished —, and still every
	position is established in logical order, after its end, its result in the result Array at its
	position, as under serial readiness."
	| script var answers |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	script := ScheduleScript named: #membersRunAheadTCW.
	script checkpoint: #c0HeldTCW.
	script checkpoint: #'end 1'.
	script order: #'end 1' before: #c0HeldTCW.
	self runSchedule: script during: [
		answers := Transaction atomic: [
			#(0 1 2) parallelCollect: [ :i |
				TransactionalCollectionTest note: 'start ' , i printString.
				i = 0 ifTrue: [ Checkpoint reach: #c0HeldTCW ].
				TransactionalCollectionTest note: 'end ' , i printString.
				i * 10 ] ] ].
	self assert: #(0 10 20) asArray equals: answers asArray.
	self assert: (self indexOf: #'end 1' occurrence: 1) < (self indexOf: #childEstablished occurrence: 1).
	#(0 1 2) do: [ :i |
		self assert: (self indexOf: ('end ' , i printString) asSymbol occurrence: 1)
			< (self indexOf: #childEstablished occurrence: i + 1) ].
	self assert: 3 equals: (self arrivalsAt: #childEstablished)
]

{ #category : #'tests - window' }
TransactionalCollectionTest >> testEveryCompletionOrderOfThreeMembersIsEstablishedInLogicalOrder [
	"ADR-020 D.1, R.4, K.2 (M6b; slice WS-F4.2): three members that each add their own power of ten
	to a shared cell complete in each of the six orders — each holds after its start until the
	member the order puts before it has ended — and are established in logical order every time:
	each answers the sum of its predecessors' writes, the commit publishes all three, and the
	members' first executions end in the order the script forced. A member that ran ahead read the cell without its
	predecessors' writes, so its witness fails at its turn and it re-executes as the head (D.2,
	E.1). Needs a window of at least 2, so that the three run at once."
	| cell |
	RuntimeDiagnostics speculationWindow < 2 ifTrue: [
		^ self skip: 'needs a speculation window of at least 2 (ADR-020 J.2)' ].
	cell := SharedStorage size: 1 initial: 0.
	#(#(0 1 2) #(0 2 1) #(1 0 2) #(1 2 0) #(2 0 1) #(2 1 0)) do: [ :order |
		| script var answers firsts |
		cell at: 1 put: 0.
		script := ScheduleScript named: ('completionOrder' , (order inject: '' into: [ :a :e | a , e printString ])) asSymbol.
		2 to: 3 do: [ :k |
			script checkpoint: ('ordered ' , (order at: k) printString) asSymbol for: nil occurrence: 1.
			script checkpoint: ('ended ' , (order at: k - 1) printString) asSymbol for: nil occurrence: 1.
			script
				order: ('ended ' , (order at: k - 1) printString) asSymbol
				before: ('ordered ' , (order at: k) printString) asSymbol ].
		self runSchedule: script during: [
			answers := Transaction atomic: [
				#(0 1 2) parallelCollect: [ :i | | seen |
					(order indexOf: i) > 1 ifTrue: [ Checkpoint reach: ('ordered ' , i printString) asSymbol ].
					seen := cell at: 1.
					cell at: 1 put: seen + (10 raisedTo: i).
					TransactionalCollectionTest note: 'ended ' , i printString.
					seen ] ] ].
		self assert: #(0 1 11) asArray equals: answers asArray.
		self assert: 111 equals: (cell at: 1).
		firsts := order collect: [ :i | self indexOf: ('ended ' , i printString) asSymbol occurrence: 1 ].
		self assert: ((firsts at: 1) < (firsts at: 2) and: [ (firsts at: 2) < (firsts at: 3) ]) ]
]

{ #category : #fixtures }
TransactionalCollectionTest class >> sharedSlots: anInteger [
	"Answer { slots. footprints }: anInteger slots of an Array in a fresh shared region managed by
	the calling process, and their registered singleton footprints in slot order — what
	BorrowRequest exclusiveEach: lends one per position (the fixture of R-20.13.2-01 and example 26,
	ADR-020 I.2)."
	| shared slots |
	shared := SharedRegion create.
	slots := shared allocateDuring: [ Array new: anInteger ].
	^ { slots. ((1 to: anInteger) collect: [ :k | shared control registerRangeOf: slots from: k length: 1 ]) asArray }
]

{ #category : #tasks }
TransactionalCollectionTest class >> grantedMembersIn: aRole count: anInteger reading: aSlot hold: aHold out: anOut [
	"In a task named aRole, the manager of anInteger fresh slots (sharedSlots:): anInteger members
	under the plan that lends slot i to position i - 1 (BorrowRequest exclusiveEach:). Each names
	itself and notes its start. C0 is held at aHold, then writes 7 into slot 1; the member at
	position aSlot - 1, but C0, writes 99 into slot aSlot; every other member reads slot aSlot, a
	denial answering #denied. The answers go into anOut, outside the transaction, and after them
	what slot aSlot holds once the transaction has committed."
	| fixture slots aPlan answers |
	Processor activeProcess name: aRole.
	fixture := self sharedSlots: anInteger.
	slots := fixture at: 1.
	aPlan := BorrowRequest exclusiveEach: (fixture at: 2).
	answers := Transaction atomic: [
		((1 to: slots size) asArray
			parallelCollect: [ :position |
				TransactionalCollectionTest nameAndNoteAt: position - 1.
				TransactionalCollectionTest note: 'started C' , (position - 1) printString.
				position = 1
					ifTrue: [
						Checkpoint reach: aHold.
						slots at: 1 put: 7.
						#written ]
					ifFalse: [
						position = aSlot
							ifTrue: [
								slots at: aSlot put: 99.
								#updated ]
							ifFalse: [ [ slots at: aSlot ] on: OwnershipError do: [ :failure | failure return: #denied ] ] ] ]
			under: aPlan) asArray ].
	answers doWithIndex: [ :each :k | anOut at: k put: each ].
	anOut at: anInteger + 1 put: (slots at: aSlot).
	^ #done
]

{ #category : #tasks }
TransactionalCollectionTest class >> boxedMembersIn: aRole out: anOut [
	"In a task named aRole, the manager of a fresh shared region holding two boxes
	(TransactionalBoxFixture), each registered as a subregion of its own and lent to one position
	(BorrowRequest exclusiveEach:). C0 is held at #c0HeldTCB, then stores 7 into its box — an
	instance-variable store under its grant —; C1 notes its start and reads C0's box with an
	instance-variable load, a bytecode access that C0's grant, a preceding position's, excludes.
	The answers and C0's box's contents after the commit go into anOut."
	| shared boxes footprints answers |
	Processor activeProcess name: aRole.
	shared := SharedRegion create.
	boxes := shared allocateDuring: [ Array with: TransactionalBoxFixture new with: TransactionalBoxFixture new ].
	footprints := (boxes collect: [ :box | shared registerSubregionContaining: { box } ]) asArray.
	answers := Transaction atomic: [
		(#(1 2)
			parallelCollect: [ :position |
				TransactionalCollectionTest nameAndNoteAt: position - 1.
				TransactionalCollectionTest note: 'started C' , (position - 1) printString.
				position = 1
					ifTrue: [
						Checkpoint reach: #c0HeldTCB.
						(boxes at: 1) contents: 7.
						#written ]
					ifFalse: [ (boxes at: 1) contents ] ]
			under: (BorrowRequest exclusiveEach: footprints)) asArray ].
	answers doWithIndex: [ :each :k | anOut at: k put: each ].
	anOut at: 3 put: (boxes at: 1) contents.
	^ #done
]

{ #category : #tasks }
TransactionalCollectionTest class >> exhaustingReadsOf: aStorage out: anOut [
	"In a task named 'ownerTCX': C0 is held at #c0HeldTCX; C1 notes its start and reads every cell
	of aStorage — more distinct locations than a witness log takes (ADR-020 F.6: 2^16 entries) —,
	answering their sum. The answers go into anOut."
	| answers |
	Processor activeProcess name: 'ownerTCX'.
	answers := Transaction atomic: [
		(#(0 1) parallelCollect: [ :i |
			TransactionalCollectionTest nameAndNoteAt: i.
			TransactionalCollectionTest note: 'started C' , i printString.
			i = 0
				ifTrue: [
					Checkpoint reach: #c0HeldTCX.
					#c0 ]
				ifFalse: [ | var sum |
					sum := 0.
					1 to: aStorage size do: [ :k | sum := sum + (aStorage at: k) ].
					sum ] ]) asArray ].
	answers doWithIndex: [ :each :k | anOut at: k put: each ].
	^ #done
]

{ #category : #tasks }
TransactionalCollectionTest class >> promotionReading: aCell early: aBoolean out: anOut [
	"In a task named 'ownerTCP': C0 is held at #c0HeldTCP, then writes 5 into aCell. C1 notes its
	start; it reads aCell before (aBoolean, its read noted) or after #c1HeldTCP, where it is held
	until C0 is established, and answers what it read. The answers go into anOut. After the hold C1
	yields, ending its quantum, so that its next quantum's poll — where a candidate whose turn has
	come is promoted (ADR-020 J.3) — runs before it reads or completes: under the parallel
	executor C1 may reach #c1HeldTCP only after C0's establishment and pass it without a hold, and
	without the yield it then read or completed as a candidate in the same quantum (WS-D6.2, found
	at one of 1000 parallel seeds)."
	| answers |
	Processor activeProcess name: 'ownerTCP'.
	answers := Transaction atomic: [
		(#(0 1) parallelCollect: [ :i |
			TransactionalCollectionTest nameAndNoteAt: i.
			TransactionalCollectionTest note: 'started C' , i printString.
			i = 0
				ifTrue: [
					Checkpoint reach: #c0HeldTCP.
					aCell at: 1 put: 5.
					#written ]
				ifFalse: [ | var seen |
					aBoolean ifTrue: [
						seen := aCell at: 1.
						TransactionalCollectionTest note: 'c1Read ' , seen printString ].
					Checkpoint reach: #c1HeldTCP.
					Processor yield.
					aBoolean ifFalse: [ seen := aCell at: 1 ].
					seen ] ]) asArray ].
	answers doWithIndex: [ :each :k | anOut at: k put: each ].
	^ #done
]

{ #category : #tasks }
TransactionalCollectionTest class >> spinningOn: aFlag out: anOut [
	"In a task named 'ownerTCS': C0 is held at #c0HeldTCS, then sets aFlag; C1 notes that it spins
	and yields until it reads aFlag set — which, run ahead as a candidate, it never does: its view
	cannot show C0's write. The answers go into anOut."
	| answers |
	Processor activeProcess name: 'ownerTCS'.
	answers := Transaction atomic: [
		(#(0 1) parallelCollect: [ :i |
			TransactionalCollectionTest nameAndNoteAt: i.
			i = 0
				ifTrue: [
					Checkpoint reach: #c0HeldTCS.
					aFlag at: 1 put: true.
					#set ]
				ifFalse: [
					TransactionalCollectionTest note: #spinningTCS.
					[ aFlag at: 1 ] whileFalse: [ Processor yield ].
					#done ] ]) asArray ].
	answers doWithIndex: [ :each :k | anOut at: k put: each ].
	^ #done
]

{ #category : #tasks }
TransactionalCollectionTest class >> doomedSpinBy: aTrigger log: aLog [
	"In a task named 'ownerTCD': the transaction notes its attempt and reads aTrigger before its
	operation. In its first attempt C1 runs ahead as a candidate and spins without reading anything,
	its ifCurtailed: block noting a cancellation that would reach it; C0 is held at #c0HeldTCD
	while the test writes aTrigger, then reads it, which dooms the transaction (the trigger of R.5).
	The transaction retries; in its second attempt C1 does not spin. The task logs the answers."
	| answers |
	Processor activeProcess name: 'ownerTCD'.
	answers := Transaction atomic: [ | first |
		TransactionalCollectionTest note: #attemptTCD.
		first := (RuntimeDiagnostics checkpointTrace count: [ :each | each == #attemptTCD ]) = 1.
		aTrigger at: 1.
		(#(0 1) parallelCollect: [ :i |
			TransactionalCollectionTest nameAndNoteAt: i.
			i = 0
				ifTrue: [
					Checkpoint reach: #c0HeldTCD.
					aTrigger at: 1 ]
				ifFalse: [
					first ifTrue: [
						[ TransactionalCollectionTest note: #c1SpinsTCD.
						  [ true ] whileTrue: [ Processor yield ] ]
							ifCurtailed: [ TransactionalCollectionTest note: #c1CurtailedTCD ] ].
					#c1 ] ]) asArray ].
	answers doWithIndex: [ :each :k | aLog at: k put: each ].
	^ #done
]

{ #category : #tasks }
TransactionalCollectionTest class >> nestedMembersIn: aRole count: anInteger out: anOut [
	"In a task named aRole: anInteger members, each of which names itself and admits a
	parallelCollect: of its own — which a candidate does only at its turn — and answers its
	position plus the nested member's answer; C0 is held at #c0HeldTCL first. The sum of the answers
	goes into anOut."
	| answers |
	Processor activeProcess name: aRole.
	answers := Transaction atomic: [
		((0 to: anInteger - 1) asArray parallelCollect: [ :i |
			TransactionalCollectionTest nameAndNoteAt: i.
			i = 0 ifTrue: [ Checkpoint reach: #c0HeldTCL ].
			i + (#(1) parallelCollect: [ :x | x ]) first ]) asArray ].
	anOut at: 1 put: (answers inject: 0 into: [ :sum :each | sum + each ]).
	^ #done
]

{ #category : #'tests - candidates' }
TransactionalCollectionTest >> testACandidateWaitsForItsTurnAtAPrecedingPositionsGrant [
	"ADR-020 J.3, D.3, I.1, N.1 (D35, question 10; slice WS-F4.2): slot 1 lent to C0 and slot 2 to C1
	(BorrowRequest exclusiveEach:, transaction-local grants accepted at the admission). C0 is held
	until the test has seen C1 waiting: C1, run ahead as a candidate, reads slot 1, which C0's
	grant — a preceding position's — excludes, so its access parks for its turn before the verdict
	reaches its evaluation — its record a #candidate, #awaitingTurn, on #turn — instead of
	receiving OwnershipError. Released, C0 writes 7 into slot 1 and is established, its grant
	returned; C1 is promoted at its turn (#childPromoted) and executes the read again under the
	authority then applicable — admitted, reading C0's write from the delta. Each callback ran
	once, nothing was invalidated, and the commit publishes slot 1."
	| out script var seen |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	out := SharedStorage size: 3 initial: nil.
	script := ScheduleScript named: #candidateAtAGrantTCJ.
	script checkpoint: #c0HeldTCJ for: 'C0' occurrence: 1.
	script checkpoint: #lookedTCJ.
	script order: #lookedTCJ before: #c0HeldTCJ.
	self runSchedule: script during: [
		| task |
		task := Task execute: [
			TransactionalCollectionTest grantedMembersIn: 'ownerTCJ' count: 2 reading: 1 hold: #c0HeldTCJ out: out ].
		self waitUntil: 'C1' waitsOn: #turn.
		seen := self waitForMemberAt: 1 in: #awaitingTurn.
		Checkpoint reach: #lookedTCJ.
		self assert: #done equals: task observation value ].
	self assert: #(#written 7 7) asArray equals: { out at: 1. out at: 2. out at: 3 }.
	self assert: seen notNil.
	self assert: { #candidate. #awaitingTurn } equals: { seen at: 13. seen at: 14 }.
	self assert: 1 equals: (self arrivalsAt: #'started C1').
	self assert: 1 equals: (self arrivalsAt: #childPromoted).
	self assert: 0 equals: (self arrivalsAt: #childInvalidated)
]

{ #category : #'tests - candidates' }
TransactionalCollectionTest >> testACandidatesInstanceVariableAccessWaitsForItsTurn [
	"ADR-020 J.3, D.3 (slice WS-F4.2; the bytecode leg): two boxes of a shared region, each a
	subregion lent to one position. C0 is held until the test has seen C1 waiting: C1, a
	candidate, loads the instance variable of C0's box — the bytecode loop's own access, no
	primitive in between — and the barrier's slow path, finding C0's grant, a preceding
	position's, answers Denied::Turn: the instruction parks under a ReExecute frame for C1's turn,
	its record #awaitingTurn, instead of OwnershipError. Released, C0 stores 7 and is established;
	C1 is promoted, and the frame executes the load again under the authority then applicable,
	reading C0's 7. C1 ran once, nothing was invalidated, and the commit publishes the store."
	| out script var seen |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	out := SharedStorage size: 3 initial: nil.
	script := ScheduleScript named: #candidateAtABoxTCB.
	script checkpoint: #c0HeldTCB for: 'C0' occurrence: 1.
	script checkpoint: #lookedTCB.
	script order: #lookedTCB before: #c0HeldTCB.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest boxedMembersIn: 'ownerTCB' out: out ].
		self waitUntil: 'C1' waitsOn: #turn.
		seen := self waitForMemberAt: 1 in: #awaitingTurn.
		Checkpoint reach: #lookedTCB.
		self assert: #done equals: task observation value ].
	self assert: #(#written 7 7) asArray equals: { out at: 1. out at: 2. out at: 3 }.
	self assert: seen notNil.
	self assert: { #candidate. #awaitingTurn } equals: { seen at: 13. seen at: 14 }.
	self assert: 1 equals: (self arrivalsAt: #'started C1').
	self assert: 1 equals: (self arrivalsAt: #childPromoted).
	self assert: 0 equals: (self arrivalsAt: #childInvalidated)
]

{ #category : #tasks }
TransactionalCollectionTest class >> describingMembersIn: aRole failing: aBoolean out: anOut [
	"As boxedMembersIn:out:, with a report in the place of each box. C1 describes an exception with C0's
	report in a #projection field, or fails with it, if aBoolean. What the description says of the report
	goes into anOut."
	| shared reports first footprints said |
	Processor activeProcess name: aRole.
	shared := SharedRegion create.
	reports := #(1 2) collect: [ :each |
		shared allocateDuring: [ ProjectionReportFixture source: 'before' errors: nil tree: nil ] ].
	first := reports at: 1.
	footprints := (reports collect: [ :each | shared registerSubregionContaining: { each } ]) asArray.
	said := Transaction atomic: [ | description report |
		description := [ (#(1 2)
			parallelCollect: [ :position |
				TransactionalCollectionTest nameAndNoteAt: position - 1.
				position = 1
					ifTrue: [
						Checkpoint reach: #c0HeldTCD.
						first instVarNamed: 'source' put: 'written' ]
					ifFalse: [ | failure |
						failure := ProjectionFailureFixture report: first.
						aBoolean ifTrue: [ failure signal ].
						FailureDescription of: failure ] ]
			under: (BorrowRequest exclusiveEach: footprints)) asArray at: 2 ]
				on: CollectionFailure
				do: [ :e | e return: e failures first ].
		report := description fieldAt: #report ifAbsent: [ nil ].
		{ report isUnreadable. report fieldAt: #source ifAbsent: [ nil ] } ].
	anOut at: 1 put: (said at: 1).
	anOut at: 2 put: (said at: 2).
	^ #done
]

{ #category : #'tests - candidates' }
TransactionalCollectionTest >> testACandidateDescribesWhatAPrecedingPositionHoldsAtItsTurn [
	"ADR-020 J.3, F.6; §19.11.5. The encoder asks whether C1 may read the report that C0 holds. The answer may
	not reach a candidate, and an export cannot wait: C1 stops, waits for its turn, and describes the
	report when it runs again as the head, with what C0 has written. It was marked unreadable where C1 was
	faster than C0."
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	#(false true) do: [ :failing | | out script var seen |
		out := SharedStorage size: 2 initial: nil.
		script := ScheduleScript named: (failing ifTrue: [ #candidateFailsTCD ] ifFalse: [ #candidateDescribesTCD ]).
		script checkpoint: #c0HeldTCD for: 'C0' occurrence: 1.
		script checkpoint: #lookedTCD.
		script order: #lookedTCD before: #c0HeldTCD.
		self runSchedule: script during: [
			| task |
			task := Task execute: [
				TransactionalCollectionTest describingMembersIn: 'ownerTCD' failing: failing out: out ].
			seen := self waitForMemberAt: 1 in: #awaitingTurn.
			Checkpoint reach: #lookedTCD.
			self assert: #done equals: task observation value ].
		self assert: #candidate equals: (seen at: 13).
		self assert: { false. 'written' } equals: { out at: 1. out at: 2 } ]
]

{ #category : #'tests - candidates' }
TransactionalCollectionTest >> testACandidatesExhaustedWitnessWaitsForItsTurn [
	"ADR-020 F.6's first bullet, J.3 (slice WS-F4.2): C1, run ahead as a candidate while C0 is held,
	reads more distinct cells than its witness log can record a datum for: the log is exhausted, so
	C1 stops — its execution discarded, the name it gave itself with it — and waits for its turn,
	listed #awaitingTurn as a #candidate without a record (ChildPhase::Restart), instead of handing
	an exhaustion in. Released, C0 is established, and C1 re-executes as the head, which records
	no datum, reads every cell and completes: its sum is the cells', it was neither promoted nor
	invalidated, and no operation-level failure ends the collection."
	| cells out script var seen |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	cells := SharedStorage size: 70000 initial: 1.
	out := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #exhaustedWitnessTCX.
	script checkpoint: #c0HeldTCX for: 'C0' occurrence: 1.
	script checkpoint: #lookedTCX.
	script order: #lookedTCX before: #c0HeldTCX.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest exhaustingReadsOf: cells out: out ].
		seen := self waitForMemberAt: 1 in: #awaitingTurn.
		Checkpoint reach: #lookedTCX.
		self assert: #done equals: task observation value ].
	self assert: { #c0. 70000 } equals: { out at: 1. out at: 2 }.
	self assert: { nil. #candidate. #awaitingTurn } equals: { seen at: 2. seen at: 13. seen at: 14 }.
	self assert: 2 equals: (self arrivalsAt: #'started C1').
	self assert: 0 equals: (self arrivalsAt: #childPromoted).
	self assert: 0 equals: (self arrivalsAt: #childInvalidated)
]

{ #category : #'tests - candidates' }
TransactionalCollectionTest >> testACandidatesDenialByALaterPositionsGrantHolds [
	"ADR-020 D.3, D.2 item 3, I.1, I.2 (D35, question 10 and its clarification; slice WS-F4.2): slots
	1 to 3 lent one per position. C0 is held until C1 has completed: C1, run ahead as a candidate,
	reads slot 3, which C2's grant — a later position's — excludes: OwnershipError, which it
	handles, and its verdict entry, decided by a position that does not precede it, holds at its
	establishment as recorded (the authority then applicable, §20.13.3), so C1 is established with
	its #denied without a re-execution; C2 writes 99 into slot 3. Each callback ran once, nothing
	was invalidated, and the commit publishes slot 3."
	| out script |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	out := SharedStorage size: 4 initial: nil.
	script := ScheduleScript named: #laterDenialHoldsTCK.
	script checkpoint: #c0HeldTCK for: 'C0' occurrence: 1.
	script checkpoint: #childCompleted for: 'C1' occurrence: 1.
	script order: #childCompleted before: #c0HeldTCK.
	self runSchedule: script during: [
		| task |
		task := Task execute: [
			TransactionalCollectionTest grantedMembersIn: 'ownerTCK' count: 3 reading: 3 hold: #c0HeldTCK out: out ].
		self assert: #done equals: task observation value ].
	self assert: #(#written #denied #updated 99) asArray equals: { out at: 1. out at: 2. out at: 3. out at: 4 }.
	#(0 1 2) do: [ :i | self assert: 1 equals: (self arrivalsAt: ('started C' , i printString) asSymbol) ].
	self assert: 0 equals: (self arrivalsAt: #childInvalidated)
]

{ #category : #'tests - candidates' }
TransactionalCollectionTest >> testAValidCandidateIsPromotedAndContinuesAsTheHead [
	"ADR-020 J.3, C.3 (slice WS-F4.2): C1 starts ahead of C0 as a candidate — C0 is held until C1's
	start — and is held before any read until C0 has been established. At its turn it is promoted:
	it validates (nothing read, nothing stale), passes #childPromoted and continues as the head,
	whose next read consults the delta: it reads C0's 5. It ran once, nothing was invalidated."
	| cell out script |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	cell := SharedStorage size: 1 initial: 0.
	out := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #validPromotionTCP.
	script checkpoint: #c0HeldTCP for: 'C0' occurrence: 1.
	script checkpoint: #'started C1' for: 'C1' occurrence: 1.
	script order: #'started C1' before: #c0HeldTCP.
	script checkpoint: #c1HeldTCP for: 'C1' occurrence: 1.
	script checkpoint: #childEstablished for: 'ownerTCP' occurrence: 1.
	script order: #childEstablished before: #c1HeldTCP.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest promotionReading: cell early: false out: out ].
		self assert: #done equals: task observation value ].
	self assert: #(#written 5) asArray equals: { out at: 1. out at: 2 }.
	self assert: 5 equals: (cell at: 1).
	self assert: 1 equals: (self arrivalsAt: #'started C1').
	self assert: 1 equals: (self arrivalsAt: #childPromoted).
	self assert: 0 equals: (self arrivalsAt: #childInvalidated)
]

{ #category : #'tests - candidates' }
TransactionalCollectionTest >> testAnInvalidCandidateReexecutesAsTheHeadAtItsTurn [
	"ADR-020 J.3, D.2 item 2, E.2 (slice WS-F4.2): C1 runs ahead of C0 as a candidate and reads the
	cell C0 then writes — 0, a datum of its witness —; C0 is held until that read, and C1 then
	until C0 has been established. At its turn C1's promotion finds its datum contradicted by the
	delta: it discards itself and re-executes as the head (no #childPromoted, no owner's
	#childInvalidated: its own discovery, E.2), reading C0's 5 this time."
	| cell out script |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	cell := SharedStorage size: 1 initial: 0.
	out := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #invalidPromotionTCQ.
	script checkpoint: #c0HeldTCP for: 'C0' occurrence: 1.
	script checkpoint: #'c1Read 0'.
	script order: #'c1Read 0' before: #c0HeldTCP.
	script checkpoint: #c1HeldTCP for: 'C1' occurrence: 1.
	script checkpoint: #childEstablished for: 'ownerTCP' occurrence: 1.
	script order: #childEstablished before: #c1HeldTCP.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest promotionReading: cell early: true out: out ].
		self assert: #done equals: task observation value ].
	self assert: #(#written 5) asArray equals: { out at: 1. out at: 2 }.
	self assert: #(#'c1Read 0' #'c1Read 5') asArray equals: (self notesBeginningWith: 'c1Read ').
	self assert: 2 equals: (self arrivalsAt: #'started C1').
	self assert: 0 equals: (self arrivalsAt: #childPromoted).
	self assert: 0 equals: (self arrivalsAt: #childInvalidated)
]

{ #category : #'tests - candidates' }
TransactionalCollectionTest >> testASpinningCandidateIsRestartedAtItsTurn [
	"ADR-020 J.3 (slice WS-F4.2: 'a candidate that waits on shared state its predecessor writes is
	promoted or restarted when its turn comes, instead of spinning'): C1 runs ahead as a candidate
	and spins until a flag is set — C0 is held until C1 spins —; C0 then sets it, which C1's view
	cannot show. At C1's turn its quantum's poll finds the turn flag: its witness (flag, false)
	meets C0's true in the delta, so it restarts as the head, reads the flag set and completes —
	never left spinning."
	| flag out script |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	flag := SharedStorage size: 1 initial: false.
	out := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #spinningCandidateTCS.
	script checkpoint: #c0HeldTCS for: 'C0' occurrence: 1.
	script checkpoint: #spinningTCS for: 'C1' occurrence: 1.
	script order: #spinningTCS before: #c0HeldTCS.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest spinningOn: flag out: out ].
		self assert: #done equals: task observation value ].
	self assert: #(#set #done) asArray equals: { out at: 1. out at: 2 }.
	self assert: (flag at: 1).
	self assert: 2 equals: (self arrivalsAt: #spinningTCS).
	self assert: 0 equals: (self arrivalsAt: #childInvalidated)
]

{ #category : #'tests - candidates' }
TransactionalCollectionTest >> testACandidatesDoomIsFoundByThePoll [
	"ADR-020 E.3 and its note (slice WS-F4.2): C1 runs ahead as a candidate and spins without reading
	anything — no read can meet the doom for it —, while C0 is held and the test writes the trigger
	the transaction read before its operation; released, C0 reads it and dooms the transaction
	(#familyDoomed). C1 finds the doom at its next quantum's poll and abandons, its frames dropped
	without their cleanups (its ifCurtailed: block never runs); the whole transaction retries, and
	its second attempt commits."
	| trigger log script |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	trigger := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #doomFoundByThePollTCD.
	script checkpoint: #c0HeldTCD for: 'C0' occurrence: 1.
	script checkpoint: #triggerWrittenTCD.
	script order: #triggerWrittenTCD before: #c0HeldTCD.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest doomedSpinBy: trigger log: log ].
		Checkpoint await: #c1SpinsTCD.
		Checkpoint await: #c0HeldTCD.
		trigger at: 1 put: 1.
		Checkpoint reach: #triggerWrittenTCD.
		self assert: #done equals: task observation value ].
	self assert: #(1 #c1) asArray equals: { log at: 1. log at: 2 }.
	self assert: 2 equals: (self arrivalsAt: #attemptTCD).
	self assert: 1 equals: (self arrivalsAt: #c1SpinsTCD).
	self assert: 1 equals: (self arrivalsAt: #familyDoomed).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 0 equals: (self arrivalsAt: #c1CurtailedTCD)
]

{ #category : #'tests - candidates' }
TransactionalCollectionTest >> testCandidatesWaitingForTheirTurnHoldNoWorker [
	"ADR-020 K.3, J.3, H.6 (§27.4; slice WS-F4.2): forty members each admit a parallelCollect: of
	their own, which a candidate does only at its turn. C0 is held until every member the window
	lets run ahead — up to the window, every worker's worth and more under the parallel executor —
	waits on #turn at its nested admission: they hold no worker and help nobody, the frontier's
	member, C0, still runs once released, and each later member is promoted in turn, admits its
	nested operation as the head and completes."
	| expected out script |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	expected := RuntimeDiagnostics speculationWindow min: 39.
	out := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #turnWaitsHoldNoWorkerTCL.
	script checkpoint: #c0HeldTCL for: 'C0' occurrence: 1.
	script checkpoint: #lookedTCL.
	script order: #lookedTCL before: #c0HeldTCL.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest nestedMembersIn: 'ownerTCL' count: 40 out: out ].
		self waitUntil: 'C0' waitsOn: #checkpoint.
		self waitUntilTurnWaitsReach: expected.
		Checkpoint reach: #lookedTCL.
		self assert: #done equals: task observation value ].
	self assert: ((0 to: 39) asArray inject: 40 into: [ :sum :each | sum + each ]) equals: (out at: 1)
]

{ #category : #waiting }
TransactionalCollectionTest >> waitUntilTurnWaitsReach: anInteger [
	"Yield until at least anInteger processes are parked on #turn."
	1 to: 2000000 do: [ :i |
		(RuntimeDiagnostics processes count: [ :row | (row at: 4) == #waiting and: [ (row at: 5) == #turn ] ])
			>= anInteger ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'fewer than ' , anInteger printString , ' members ever waited on #turn'
]

{ #category : #'tests - views' }
TransactionalCollectionTest >> testALaterMemberReadsItsPredecessorsEstablishedWrites [
	"ADR-020 C.3 step 2 (§16.7.3: E_i = S ⊕ P ⊕ A_0 ⊕ … ⊕ A_{i-1}): each member reads the shared cell
	its predecessors wrote, from the family's delta, after the parent's own write (P); nothing is
	published before the outer commit, which publishes the last member's value."
	| cell answers |
	cell := SharedStorage size: 1 initial: 0.
	answers := Transaction atomic: [
		cell at: 1 put: 10.
		#(1 2 3) parallelCollect: [ :i |
			cell at: 1 put: (cell at: 1) + i.
			cell at: 1 ] ].
	self assert: #(11 13 16) asArray equals: answers asArray.
	self assert: 16 equals: (cell at: 1)
]

{ #category : #'tests - views' }
TransactionalCollectionTest >> testTheParentReadsAndWritesWhatItsMembersWrote [
	"ADR-020 C.6 (the fold; ADR-019 J.7, §16.3): after the operation the parent reads what its
	members wrote — a shared cell, now in its redo buffer, and an object of a shared region the
	parent allocated in the transaction, which the fold wrote in place, the object being the
	parent's own — and writes the object again in place; the commit publishes the parent's later
	write, so no redo entry of the family overwrote it."
	| cell shared answer |
	cell := SharedStorage size: 1 initial: 0.
	shared := SharedRegion create.
	answer := Transaction atomic: [ | object |
		object := shared allocateDuring: [ Array with: #parent ].
		cell at: 1 put: 5.
		#(1 2) parallelDo: [ :i |
			i = 1
				ifTrue: [ object at: 1 put: #member ]
				ifFalse: [ cell at: 1 put: (cell at: 1) * 2 ] ].
		{ cell at: 1. object at: 1. object at: 1 put: #later. object } ].
	self assert: 10 equals: (answer at: 1).
	self assert: #member equals: (answer at: 2).
	self assert: 10 equals: (cell at: 1).
	RuntimeDiagnostics collectGarbage.
	self assert: #later equals: ((answer at: 4) at: 1)
]

{ #category : #'tests - views' }
TransactionalCollectionTest >> testAMemberWritesAnObjectItsPredecessorAllocated [
	"ADR-020 D.4, C.6 (R.4): C0 allocates an object of a shared region — in its own chunks — and
	stores it into a shared slot; its establishment relabels its chunks into the parent's label.
	C1 reads the slot from the delta and writes the object, the parent's now, through its own redo
	buffer; the fold writes it in place, and the commit publishes the slot."
	| shared slot answer |
	shared := SharedRegion create.
	slot := shared allocateDuring: [ Array new: 1 ].
	answer := Transaction atomic: [
		#(0 1) parallelDo: [ :i |
			i = 0
				ifTrue: [ slot at: 1 put: (shared allocateDuring: [ Array with: #first ]) ]
				ifFalse: [ (slot at: 1) at: 1 put: #second ] ].
		(slot at: 1) at: 1 ].
	self assert: #second equals: answer.
	RuntimeDiagnostics collectGarbage.
	self assert: #second equals: ((slot at: 1) at: 1)
]

{ #category : #'tests - views' }
TransactionalCollectionTest >> testTheCounterexamplesBodyRunsItsCallbacksInEnumerationOrder [
	"R-20.13.2-01's legs that need no plan grant (§20.13.2; ADR-020 I.2, J.1, R.2; the row completes
	with WS-A10.2, whose transaction-local grants its disjoint plan needs): §20.13.2's body over two
	slots of a shared region, without its plan — C0 reads slot 2, C1 writes 99 into it —, run inside
	a transaction: C0 runs before C1 in enumeration order — serial members under a window of 0, a
	script under a wider one (I.2, K.2) —, each in a child transaction of its own, so C0 reads the
	value from before the transaction, and the outer commit publishes C1's write, which, buffered
	in C1's own redo, never reaches C0 whatever the physical order."
	| shared storage script var answers |
	shared := SharedRegion create.
	storage := shared allocateDuring: [ Array with: #first with: #second ].
	script := ScheduleScript named: #counterexampleOrderTC.
	script checkpoint: #'counterexample C0'.
	script checkpoint: #'counterexample C1'.
	script order: #'counterexample C0' before: #'counterexample C1'.
	self runSchedule: script during: [
		answers := Transaction atomic: [
			#(1 2) parallelCollect: [ :position |
				TransactionalCollectionTest note: 'counterexample C' , (position - 1) printString.
				position = 1
					ifTrue: [ storage at: 2 ]
					ifFalse: [
						storage at: 2 put: 99.
						#updated ] ] ] ].
	self assert: #(#second #updated) asArray equals: answers asArray.
	self assert: 99 equals: (storage at: 2).
	self
		assert: #(#'counterexample C0' #'counterexample C1') asArray
		equals: (self notesBeginningWith: 'counterexample ')
]

{ #category : #'tests - views' }
TransactionalCollectionTest >> testAReductionEstablishesItsNodesInPostorder [
	"ADR-020 D.1, H.1, K.4 (§12.3, §12.5): a fixed tree's combining nodes are members established in
	left-to-right postorder — over 0 and 1 2 3 4: (0+1), (2+3), (1+5), (6+4) —, each starting once
	its operands are established results: under a window of 0 once its predecessor in postorder is
	established, under a wider one (M6b) the two nodes over the leaves at once, in either order,
	the third after both, the root after the third."
	| sum nodes |
	sum := Transaction atomic: [
		#(1 2 3 4) parallelReduceFixed: [ :a :b |
				TransactionalCollectionTest note: 'node ' , a printString , ' ' , b printString.
				a + b ]
			initial: 0 ].
	self assert: 10 equals: sum.
	nodes := self notesBeginningWith: 'node '.
	self assert: ((nodes copyFrom: 1 to: 2) includes: #'node 0 1').
	self assert: ((nodes copyFrom: 1 to: 2) includes: #'node 2 3').
	self assert: #(#'node 1 5' #'node 6 4') asArray equals: (nodes copyFrom: 3 to: 4).
	self assert: 4 equals: (self arrivalsAt: #childEstablished)
]

{ #category : #'tests - nesting' }
TransactionalCollectionTest >> testNestedOperationsFoldIntoTheirMember [
	"ADR-020 H.6 (§4.22.9): a member admits operations of its own — a collection and a
	reduction —, whose members' writes fold into the member, which reads them before it completes;
	its establishment carries them to the outer family, and the outer commit publishes them."
	| cells answers |
	cells := SharedStorage size: 4 initial: 0.
	answers := Transaction atomic: [
		#(1 2) parallelCollect: [ :i |
			#(1 2) parallelDo: [ :j | cells at: i - 1 * 2 + j put: i * 10 + j ].
			(#(1 2) parallelReduceFixed: [ :a :b | a + b ] initial: (cells at: i - 1 * 2 + 1))
				+ (cells at: i - 1 * 2 + 2) ] ].
	self assert: #(26 46) asArray equals: answers asArray.
	self assert: #(11 12 21 22) asArray equals: ((1 to: 4) collect: [ :k | cells at: k ]) asArray.
	self assert: 10 equals: (self arrivalsAt: #childEstablished)
]

{ #category : #'tests - recovery' }
TransactionalCollectionTest >> testAMemberReexecutesFromItsEntryState [
	"ADR-020 D.2 item 1, E.1–E.2, K.2 (Companion §2.4): C0 names itself and reads a cell, and is
	held while the test writes the cell; its establishment finds the read stale, the owner discards
	its contribution (#childInvalidated) and C0 re-executes with the same Process: its name is back
	at its entry value, it names itself again, reads the new value and is established."
	| cell log script |
	cell := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #memberReexecutesTC1.
	script checkpoint: #c0ReadTC1 for: 'C0' occurrence: 1.
	script checkpoint: #cellWrittenTC1.
	script order: #cellWrittenTC1 before: #c0ReadTC1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest reexecutionReading: cell log: log ].
		Checkpoint await: #c0ReadTC1.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWrittenTC1.
		self assert: #done equals: task observation value ].
	self assert: 1 equals: (log at: 1).
	self assert: 1 equals: (self arrivalsAt: #childInvalidated).
	self assert: #(#'entryName C0 nil' #'entryName C0 nil') asArray equals: (self notesBeginningWith: 'entryName ').
	self assert: 2 equals: (self arrivalsAt: #c0ReadTC1)
]

{ #category : #'tests - recovery' }
TransactionalCollectionTest >> testAStaleRetainedReadRetriesTheWholeTransaction [
	"ADR-020 C.4, E.3 (D35, question 1; R.5's trigger): the parent read a trigger before its
	operation; C0 is held while the test writes the trigger, then reads it: its extension finds the
	parent's retained read stale and dooms the transaction (#familyDoomed), every member stops, the
	operation is abandoned and the whole outer attempt retries (#atomicRetrying), its second attempt
	reading the new value."
	| trigger log script |
	trigger := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #staleRetainedReadTC2.
	script checkpoint: #c0HeldTC2 for: 'C0' occurrence: 1.
	script checkpoint: #triggerWrittenTC2.
	script order: #triggerWrittenTC2 before: #c0HeldTC2.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest doomBy: trigger log: log ].
		Checkpoint await: #c0HeldTC2.
		trigger at: 1 put: 1.
		Checkpoint reach: #triggerWrittenTC2.
		self assert: #done equals: task observation value ].
	self assert: #(1 1) asArray equals: { log at: 1. log at: 2 }.
	self assert: 2 equals: (self arrivalsAt: #attemptTC2).
	self assert: 1 equals: (self arrivalsAt: #familyDoomed).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #'tests - recovery' }
TransactionalCollectionTest >> testAMemberReexecutesItselfWithALayerOpen [
	"ADR-020 E.1–E.2, F.5 (T3.1's dropping paths, with WS-F4.1): C0 reads a cell inside an
	atomicNested: layer that allocated, and is held there while the test writes the cell; its next
	read extends, finds its own read stale and the member re-executes itself — its record rolled
	back with the layer open, the layer's chunks and reservation going with it — and answers the
	new value."
	| cell log script |
	cell := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #reexecutionWithALayerTC3.
	script checkpoint: #inLayerTC3 for: 'C0' occurrence: 1.
	script checkpoint: #cellWrittenTC3.
	script order: #cellWrittenTC3 before: #inLayerTC3.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest layerOpenReading: cell trigger: (SharedStorage size: 1 initial: 0) doomed: false log: log ].
		Checkpoint await: #inLayerTC3.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWrittenTC3.
		self assert: #done equals: task observation value ].
	RuntimeDiagnostics collectGarbage.
	self assert: 1 equals: (log at: 1).
	self assert: 2 equals: (self arrivalsAt: #inLayerTC3).
	self assert: 2 equals: (self arrivalsAt: #nestedEntered).
	self assert: 1 equals: (self arrivalsAt: #attemptTC3)
]

{ #category : #'tests - recovery' }
TransactionalCollectionTest >> testADoomedMemberDropsItsOpenLayer [
	"ADR-020 E.3, F.5 (T3.1's dropping paths, with WS-F4.1): C0 reads the trigger inside an
	atomicNested: layer that allocated and is held there while the test writes the trigger; its
	next read dooms the transaction with the layer open — the member abandons, its record and the
	layer going with it — and the whole transaction retries."
	| trigger log script |
	trigger := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #doomWithALayerTC3.
	script checkpoint: #inLayerTC3 for: 'C0' occurrence: 1.
	script checkpoint: #triggerWrittenTC3.
	script order: #triggerWrittenTC3 before: #inLayerTC3.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest layerOpenReading: (SharedStorage size: 1 initial: 0) trigger: trigger doomed: true log: log ].
		Checkpoint await: #inLayerTC3.
		trigger at: 1 put: 1.
		Checkpoint reach: #triggerWrittenTC3.
		self assert: #done equals: task observation value ].
	RuntimeDiagnostics collectGarbage.
	self assert: 1 equals: (log at: 1).
	self assert: 2 equals: (self arrivalsAt: #attemptTC3).
	self assert: 1 equals: (self arrivalsAt: #familyDoomed).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #'tests - recovery' }
TransactionalCollectionTest >> testADiscardedContributionTakesItsMergedLayer [
	"ADR-020 D.2 item 1, E.1, B.2 (T3.1's dropping paths, with WS-F4.1): C0 merges a layer that
	allocated and read a cell, then is held while the test writes the cell; its establishment finds
	the read stale and the owner discards its contribution — the merged layer's allocations, now
	the member's, with it — and C0 re-executes and answers the new value."
	| cell log script |
	cell := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #discardWithAMergedLayerTC4.
	script checkpoint: #mergedTC4 for: 'C0' occurrence: 1.
	script checkpoint: #cellWrittenTC4.
	script order: #cellWrittenTC4 before: #mergedTC4.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionalCollectionTest mergedLayerReading: cell log: log ].
		Checkpoint await: #mergedTC4.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWrittenTC4.
		self assert: #done equals: task observation value ].
	RuntimeDiagnostics collectGarbage.
	self assert: 1 equals: (log at: 1).
	self assert: 1 equals: (self arrivalsAt: #childInvalidated).
	self assert: 2 equals: (self arrivalsAt: #nestedMerged)
]

{ #category : #'tests - cancellation' }
TransactionalCollectionTest >> testAFailureWithAnAcceptedCancellationEndsTheOwner [
	"ADR-020 E.5's first leg (§8.9: an acceptance is not undone by the failure that is selected): C0
	fails and is held with its candidate failure while the test cancels the transaction's task; the
	operation's join accepts the request as C, and the task's transfer begins there, noted in the
	attempt. Released, C0's failure is established: the CollectionFailure takes the cancelled
	outcome's place. The handler in the transaction is not asked, the cleanup runs once, the
	transaction is discarded, and the task ends as a failure that retains the cancellation."
	| conflict out log script |
	conflict := SharedStorage size: 1 initial: 0.
	out := SharedStorage size: 1 initial: nil.
	log := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #cancellationHandledOnceTC5.
	script checkpoint: #childCompleted for: 'C0' occurrence: 1.
	script checkpoint: #cancelledTC5.
	script order: #cancelledTC5 before: #childCompleted.
	self runSchedule: script during: [
		| task outcome |
		task := Task execute: [
			TransactionalCollectionTest
				failureWithCancellationIn: 'ownerTC5' conflict: conflict out: out log: log ].
		self waitUntil: 'C0' waitsOn: #checkpoint.
		task cancel.
		[ (RuntimeDiagnostics processes anySatisfy: [ :row |
			(row at: 2) = 'ownerTC5' and: [ (row at: 4) == #waiting and: [ (row at: 5) == #scope ] ] ]) ]
			whileFalse: [ Processor yield ].
		Checkpoint reach: #cancelledTC5.
		outcome := task observation awaitOutcome.
		self assert: outcome isFailed.
		self assert: outcome failureDescription retainsCancellation ].
	self assert: (log at: 1) isNil.
	self assert: 1 equals: (self arrivalsAt: #'attempt ownerTC5').
	self assert: 1 equals: (self arrivalsAt: #'cleanedUp ownerTC5').
	self assert: 0 equals: (self arrivalsAt: #'handled ownerTC5').
	self assert: (out at: 1) isNil
]

{ #category : #tasks }
TransactionalCollectionTest class >> collectOnceThenGoOn [
	"In a task named 'ownerTJA': one callback, in a process named 'C0TJA', then cancellation points."
	Processor activeProcess name: 'ownerTJA'.
	Transaction atomic: [ #(1) parallelCollect: [ :i | Processor activeProcess name: 'C0TJA'. i ] ].
	Processor yield; checkCancellation.
	^ #wentOn
]

{ #category : #waiting }
TransactionalCollectionTest >> stepsOf: aString [
	"The steps of the process named aString, or 0: a row has no name while a worker runs its process."
	^ (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = aString ] ifNone: [ ^ 0 ]) at: 6
]

{ #category : #waiting }
TransactionalCollectionTest >> outcomeWhenCancelledWhile: aString isHeldAt: aSymbol thenOwnerWaitsOn: aKind [
	"The outcome of the task of collectOnceThenGoOn, cancelled while its process aString is held at the
	checkpoint aSymbol; the owner has taken a step for the request, and waits on aKind, before the
	release. Where the owner is the one held, the callback's process has ended before the request."
	| script var outcome |
	script := ScheduleScript named: #acceptanceInAHeldJoinTJA.
	script checkpoint: aSymbol for: aString occurrence: 1.
	script checkpoint: #cancelledTJA.
	script order: #cancelledTJA before: aSymbol.
	self runSchedule: script during: [
		| before task steps |
		before := RuntimeDiagnostics processes collect: [ :row | row at: 1 ].
		task := Task execute: [ TransactionalCollectionTest collectOnceThenGoOn ].
		self waitUntil: aString waitsOn: #checkpoint.
		self waitUntil: 'ownerTJA' waitsOn: aKind.
		aString = 'ownerTJA' ifTrue: [
			[ (RuntimeDiagnostics processes reject: [ :row | before includes: (row at: 1) ]) size > 1 ]
				whileTrue: [ Processor yield ] ].
		steps := self stepsOf: 'ownerTJA'.
		task cancel.
		[ (self stepsOf: 'ownerTJA') > steps ] whileFalse: [ Processor yield ].
		self waitUntil: 'ownerTJA' waitsOn: aKind.
		Checkpoint reach: #cancelledTJA.
		outcome := task observation awaitOutcome ].
	^ outcome
]

{ #category : #'tests - cancellation' }
TransactionalCollectionTest >> testAnAcceptanceInAHeldJoinIsDelivered [
	"§8.3, §8.9, order acceptanceInAHeldJoinTJA: the join of the operation accepts the cancellation of
	its owner, and delivers it when it ends. First the request comes before the owner has accepted
	anything: the only callback is held. Then the operation has settled and the owner is held at the
	callback's establishment: the step that accepts the request ends at the hold again, and the one
	after the release does not answer the operation's result in its place."
	self assert: (self
		outcomeWhenCancelledWhile: 'C0TJA' isHeldAt: #childCompleted thenOwnerWaitsOn: #scope) isCancelled.
	self assert: (self
		outcomeWhenCancelledWhile: 'ownerTJA'
		isHeldAt: #childEstablished
		thenOwnerWaitsOn: #checkpoint) isCancelled
]

{ #category : #'tests - cancellation' }
TransactionalCollectionTest >> testAnAcceptanceOutlivesAConflict [
	"ADR-020 E.5's second leg (§17.3): as the first, but the crossing is held at
	#atomicAbortIntercepted while the test writes a cell the transaction read: the cleanup's read of
	it meets the conflict. The attempt is discarded, and the failure with it, but not the
	cancellation: the task ends cancelled, no second attempt starts, nothing is committed."
	| conflict out log script |
	conflict := SharedStorage size: 1 initial: 0.
	out := SharedStorage size: 1 initial: nil.
	log := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #acceptanceReArmedTC6.
	script checkpoint: #childCompleted for: 'C0' occurrence: 1.
	script checkpoint: #cancelledTC6.
	script order: #cancelledTC6 before: #childCompleted.
	script checkpoint: #atomicAbortIntercepted for: 'ownerTC6' occurrence: 1.
	script checkpoint: #conflictWrittenTC6.
	script order: #conflictWrittenTC6 before: #atomicAbortIntercepted.
	self runSchedule: script during: [
		| task |
		task := Task execute: [
			TransactionalCollectionTest
				failureWithCancellationIn: 'ownerTC6' conflict: conflict out: out log: log ].
		self waitUntil: 'C0' waitsOn: #checkpoint.
		task cancel.
		[ (RuntimeDiagnostics processes anySatisfy: [ :row |
			(row at: 2) = 'ownerTC6' and: [ (row at: 4) == #waiting and: [ (row at: 5) == #scope ] ] ]) ]
			whileFalse: [ Processor yield ].
		Checkpoint reach: #cancelledTC6.
		Checkpoint await: #atomicAbortIntercepted.
		conflict at: 1 put: 1.
		Checkpoint reach: #conflictWrittenTC6.
		self assert: task observation awaitOutcome isCancelled ].
	self assert: 1 equals: (self arrivalsAt: #'attempt ownerTC6').
	self assert: 0 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 0 equals: (self arrivalsAt: #'cleanedUp ownerTC6').
	self assert: 0 equals: (self arrivalsAt: #'after ownerTC6').
	self assert: nil equals: (out at: 1)
]

{ #category : #'tests - grants' }
TransactionalCollectionTest >> testAPlanThatLendsGrantsTransactionLocally [
	"ADR-020 H.2, I.1, I.6, I.8 (slices WS-F4.1, WS-A10.2): inside a transaction a plan's requests
	become transaction-local grants of the transaction, held by the invocations — once refused
	until WS-A10.2 —: a member reads the lent footprint under its read-only grant, which the
	diagnostics list with the class #transactionLocal and the transaction's age while it lives; a
	plan of snapshots only is admitted as before; and every grant has returned when the operation
	ends, before its outcome is delivered."
	| region data footprint answers |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array with: 7 with: 8 ].
	footprint := region registerRangeOf: data from: 1 length: 2.
	answers := Transaction atomic: [ | var count |
		count := 0.
		{ (#(1 2) parallelCollect: [ :i |
				(data at: i) + (RuntimeDiagnostics leases count: [ :row | (row at: 2) == #transactionLocal and: [ (row at: 7) isInteger ] ]) ]
				under: (BorrowRequest readOnly: footprint)) asArray.
		  (#(1 2) parallelCollect: [ :i | count := count + i. count ] under: #(count)) asArray.
		  RuntimeDiagnostics leases count: [ :row | (row at: 2) == #transactionLocal ] } ].
	self assert: #(8 9) asArray equals: (answers at: 1).
	self assert: #(1 2) asArray equals: (answers at: 2).
	self assert: 0 equals: (answers at: 3)
]
