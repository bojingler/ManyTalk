"The witness-model rows of §34.3 (spec §16.3, §16.7.2–16.7.13, §20.5–20.6; ADR-020 C.3–C.6, D.2–
D.6, E.3, F.1, R.1): mixed-version observations rejected (F-34.3-059, order mixedVersionsRejected,
beside the Rust companion mt-conformance::tx_rows::members_never_see_mixed_versions), reads that a
failed child's own discarded writes explain (F-34.3-060), a failure payload's dependency retained
after the child's rollback (F-34.3-061, order failurePayloadDependency), joint validation at the
outer publication of a successful child's reads, a failed child's and the parent's recovery
(F-34.3-066, orders jointValidationSuccess, jointValidationFailure and jointValidationRecovery),
in M6b, a summary recorded before a dependent read and contradicted by the actual
predecessor (F-34.3-058, order summaryContradicted), and an object that the transaction allocated in
a shared region, which nobody outside can reach: a member reads its predecessor's write of it
(F-34.3-460), and a candidate's earlier read of it is discarded (F-34.3-461, order
candidateReadsAnUnpublishedObject). Each transaction runs in a task named after
its role; members name themselves for their positions; the scripts hold a member, or the parent at
#atomicBeforeCommit, while the test commits or writes, and bind #familyDoomed, #childCompleted,
#childEstablished and #childInvalidated (ADR-020 P).

Written by WS-D6's round 1; the M6a rows (WS-T4's: the family view, the members' extensions and
the retained reads) skipped until WS-T4.1 and WS-F4.1, which runs them with members, had merged;
F-34.3-058 until round 2's WS-T4.2 and WS-F4.2 (a candidate's view and witness, members run
ahead). All of them run since; F-34.3-058's test skips under a speculation window of 0, which
runs no member ahead (skipUnlessAhead:)."
Class {
	#name : #ConformanceWitnessTest,
	#superclass : #ConformanceClosedChildCase,
	#category : 'Conformance-ClosedChildren'
}

{ #category : #callbacks }
ConformanceWitnessTest class >> pairMemberAt: anInteger x: anX y: aY seen: aSeen [
	"F-34.3-059's callback. C0 reads x and records it in aSeen, its own tentative write, which its
	establishment merges into the family's delta. C1, the head, arrives at #c1Starts059 — where the
	script holds it while another transaction commits x and y together —, then reads what C0
	recorded, from the delta, and y, which extends its view; it notes the pair and signals
	ConformanceZombieObserved when the two values come from two committed states."
	| x y |
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [
		aSeen at: 1 put: (anX at: 1).
		^ #read ].
	Checkpoint reach: #c1Starts059.
	x := aSeen at: 1.
	y := aY at: 1.
	ConformanceClosedChildCase note: 'pair059 ' , x printString , ' ' , y printString.
	x = y ifFalse: [ ConformanceZombieObserved new signal: 'x and y from two states' ].
	^ y
]

{ #category : #tasks }
ConformanceWitnessTest class >> pairReaderIn: aRole x: anX y: aY seen: aSeen log: aLog [
	"F-34.3-059's task: inside Transaction atomic: the two callbacks of pairMemberAt:x:y:seen:; a
	ConformanceZombieObserved would cross as C1's failure and reach the parent as the operation's
	CollectionFailure. The task logs the transaction's answer: C1's y, or #zombieCrossed."
	| outcome |
	ConformanceClosedChildCase named: aRole.
	outcome := [ Transaction atomic: [
			ConformanceClosedChildCase note: #attempt059.
			(#(0 1) parallelCollect: [ :i | ConformanceWitnessTest pairMemberAt: i x: anX y: aY seen: aSeen ]) at: 2 ] ]
		on: CollectionFailure
		do: [ :failure | failure return: #zombieCrossed ].
	ConformanceClosedChildCase logEntry: outcome in: aLog.
	^ #done
]

{ #category : #callbacks }
ConformanceWitnessTest class >> scratchFailureLimit: aLimit scratch: aScratch [
	"§16.7.9's example as a member: read limit -> 7; write scratch := 8, the limit plus one; read
	scratch -> 8, answered by the member's own write; signal a failure whose payload is what it read
	back."
	| read |
	ConformanceClosedChildCase note: #ran060.
	aScratch at: 1 put: (aLimit at: 1) + 1.
	read := aScratch at: 1.
	(ConformanceChildFailure payload: read) signal: 'failed with what it read back'
]

{ #category : #tasks }
ConformanceWitnessTest class >> payloadOf: aLimit into: anOut named: aRole log: aLog [
	"F-34.3-061's task: inside Transaction atomic: one member reads aLimit and fails with the limit
	plus one; the parent's handler writes the payload into anOut — a writing commit, so the commit
	validates every retained read, the failed member's included (ADR-020 F.1) — and answers it."
	| outcome |
	ConformanceClosedChildCase named: aRole.
	outcome := Transaction atomic: [
		ConformanceClosedChildCase note: #attempt061.
		[ #(0) parallelCollect: [ :i |
				(ConformanceChildFailure payload: (aLimit at: 1) + 1) signal: 'over the limit' ] ]
			on: CollectionFailure
			do: [ :failure |
				| payload |
				payload := (failure failures at: 1) fieldAt: #payload ifAbsent: [ nil ].
				anOut at: 1 put: payload.
				failure return: payload ] ].
	ConformanceClosedChildCase logEntry: outcome in: aLog.
	^ #done
]

{ #category : #callbacks }
ConformanceWitnessTest class >> jointMemberAt: anInteger a: anA b: aB [
	"F-34.3-066's callback: C0 reads a and succeeds; C1 reads b and fails."
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [ ^ anA at: 1 ].
	(ConformanceChildFailure payload: (aB at: 1)) signal: 'C1 fails after reading b'
]

{ #category : #tasks }
ConformanceWitnessTest class >> jointIn: aRole a: anA b: aB c: aC out: anOut log: aLog [
	"F-34.3-066's task: inside Transaction atomic: C0 reads a and succeeds, C1 reads b and fails;
	the parent's handler reads c and writes it into anOut — a writing commit, whose validation is
	the one joint witness of §16.7.13 over the successful child's reads, the failed child's and the
	recovery's."
	| outcome |
	ConformanceClosedChildCase named: aRole.
	outcome := Transaction atomic: [
		ConformanceClosedChildCase note: #attempt066.
		[ #(0 1) parallelCollect: [ :i | ConformanceWitnessTest jointMemberAt: i a: anA b: aB ] ]
			on: CollectionFailure
			do: [ :failure |
				anOut at: 1 put: (aC at: 1).
				failure return: #recovered ] ].
	ConformanceClosedChildCase logEntry: outcome in: aLog.
	^ #done
]

{ #category : #callbacks }
ConformanceWitnessTest class >> summaryMemberAt: anInteger x: anX out: anOut [
	"F-34.3-058's callback. C0, held at #c0Named058 until C1 has completed, then writes x := 5. C1,
	run ahead of C0's establishment as a candidate, notes its start — the moment the implicit
	summary of C0 ('success, empty delta, all locations unchanged', ADR-020 C.3, D.5) is fixed —,
	reads x, notes what it read, writes it into anOut and answers it."
	| read |
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [
		Checkpoint reach: #c0Named058.
		anX at: 1 put: 5.
		ConformanceClosedChildCase note: #c0Wrote058.
		^ #wrote ].
	ConformanceClosedChildCase note: #c1Starts058.
	read := anX at: 1.
	ConformanceClosedChildCase note: 'c1Read058 ' , read printString.
	anOut at: 1 put: read.
	^ read
]

{ #category : #tasks }
ConformanceWitnessTest class >> summaryIn: aRole x: anX out: anOut log: aLog [
	"F-34.3-058's task: inside Transaction atomic: the two callbacks of summaryMemberAt:x:out:; the
	task logs C1's answer."
	| outcome |
	ConformanceClosedChildCase named: aRole.
	outcome := Transaction atomic: [
		(#(0 1) parallelCollect: [ :i | ConformanceWitnessTest summaryMemberAt: i x: anX out: anOut ]) at: 2 ].
	ConformanceClosedChildCase logEntry: outcome in: aLog.
	^ #done
]

{ #category : #running }
ConformanceWitnessTest >> runJointOrder: aSymbol writing: aBlock [
	"F-34.3-066's scripted order aSymbol: the parent's commit is held at #atomicBeforeCommit while
	the test evaluates aBlock on { a. b. c } — an ordinary write of one of them —; the commit's
	validation fails and the transaction retries once. Answers { the log's entries. the attempts.
	the retries }."
	| a b c out log script |
	a := self newCell: 1.
	b := self newCell: 2.
	c := self newCell: 3.
	out := self newCell: nil.
	log := self newLog.
	script := ScheduleScript named: aSymbol.
	script checkpoint: #atomicBeforeCommit for: 'parent066' occurrence: 1.
	script checkpoint: #interference066.
	script order: #interference066 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent066' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceWitnessTest jointIn: 'parent066' a: a b: b c: c out: out log: log ].
		Checkpoint await: #atomicBeforeCommit.
		aBlock value: { a. b. c }.
		Checkpoint reach: #interference066.
		self assert: #done equals: task observation value ].
	^ { self entriesOf: log. self arrivalsAt: #attempt066. self arrivalsAt: #atomicRetrying }
]

{ #category : #tests }
ConformanceWitnessTest >> testMixedVersionsAreRejected [
	<conforms: 'F-34.3-059'>
	| x y seen log script |
	"§34.3 'rejection of mixed-version observations lacking one coherent base view', order
	mixedVersionsRejected (§16.3 'One consistent serialization view ... does not permit
	independently selected per-read versions', §16.7.2; ADR-020 C.4, C.5, E.3): C0 reads x (0) and
	is established, the read retained. C1 is held at its start until then, and further while
	another transaction commits x := 1 and y := 1 together; released, it reads C0's value from the
	delta and y, whose version exceeds its read version, so its extension revalidates the retained
	reads, finds C0's stale and dooms the transaction (#familyDoomed, detected by C1). No member
	observes the old x beside the new y — a ConformanceZombieObserved would cross —: the retried
	attempt reads (1, 1) and commits. The test waits for C0's establishment before it commits, so
	that the order holds whether C1 started as the head (M6a) or ahead of it (M6b, promoted at its
	turn); a candidate's own reads, which are not the head's, are not the pair the row is about."
	x := self newCell: 0.
	y := self newCell: 0.
	seen := self newCell: nil.
	log := self newLog.
	script := ScheduleScript named: #mixedVersionsRejected.
	script checkpoint: #c1Starts059 for: 'C1' occurrence: 1.
	script checkpoint: #pairCommitted059.
	script order: #pairCommitted059 before: #c1Starts059.
	script checkpoint: #childEstablished for: 'parent059' occurrence: 1.
	script checkpoint: #familyDoomed for: 'C1' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceWitnessTest pairReaderIn: 'parent059' x: x y: y seen: seen log: log ].
		Checkpoint await: #childEstablished.
		Checkpoint await: #c1Starts059.
		Transaction atomic: [
			x at: 1 put: 1.
			y at: 1 put: 1 ].
		Checkpoint reach: #pairCommitted059.
		self assert: #done equals: task observation value ].
	self assert: { 1 } equals: (self entriesOf: log).
	self assert: 2 equals: (self arrivalsAt: #attempt059).
	self assert: 0 equals: (self arrivalsAt: #'pair059 0 1').
	self assert: 1 equals: (self arrivalsAt: #'pair059 1 1')
]

{ #category : #tests }
ConformanceWitnessTest >> testAFailedChildsOwnWritesExplainItsReads [
	<conforms: 'F-34.3-060'>
	| limit scratch payload |
	"§34.3 'validation of reads satisfied by a failed child's own discarded writes' (§16.7.9's
	example: read limit -> 7, write scratch := 8, read scratch -> 8, signal Failure(payload: 8);
	§16.7.6: 'A witness must account for reads satisfied by the candidate's own preceding writes';
	ADR-020 C.3 step 1, D.3, F.1): a member does exactly that inside Transaction atomic:, and the
	parent handles the failure and commits. The payload is 8; the scratch cell keeps its value from
	before the member (0), the write discarded with the failure; the read of scratch, explained by
	the member's own write, invalidated nothing: the member ran once, no #childInvalidated, and the
	transaction committed in its first attempt."
	limit := self newCell: 7.
	scratch := self newCell: 0.
	payload := Transaction atomic: [
		ConformanceClosedChildCase note: #attempt060.
		[ #(0) parallelCollect: [ :i | ConformanceWitnessTest scratchFailureLimit: limit scratch: scratch ] ]
			on: CollectionFailure
			do: [ :failure | failure return: ((failure failures at: 1) fieldAt: #payload ifAbsent: [ #absent ]) ] ].
	self assert: 8 equals: payload.
	self assert: 0 equals: (scratch at: 1).
	self assert: 1 equals: (self arrivalsAt: #attempt060).
	self assert: 1 equals: (self arrivalsAt: #ran060).
	self assert: 0 equals: (self arrivalsAt: #childInvalidated)
]

{ #category : #tests }
ConformanceWitnessTest >> testAFailurePayloadKeepsItsDependency [
	<conforms: 'F-34.3-061'>
	| limit out log script |
	"§34.3 'retention of failure-payload dependencies after child rollback', order
	failurePayloadDependency (§16.7.9: 'the dependencies justifying that payload remain'; §20.6;
	ADR-020 D.6, F.1, C.6): a member reads limit (7) and fails with a payload derived from it (8);
	the parent recovers by writing the payload and is held at #atomicBeforeCommit, where an ordinary
	write sets limit := 9. The failed member's read was retained with its failure, so the commit's
	validation fails on it and the transaction retries; the committed outcome follows 9 — the
	payload 10 —, not the discarded 8."
	limit := self newCell: 7.
	out := self newCell: nil.
	log := self newLog.
	script := ScheduleScript named: #failurePayloadDependency.
	script checkpoint: #atomicBeforeCommit for: 'parent061' occurrence: 1.
	script checkpoint: #limitWritten061.
	script order: #limitWritten061 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent061' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceWitnessTest payloadOf: limit into: out named: 'parent061' log: log ].
		Checkpoint await: #atomicBeforeCommit.
		limit at: 1 put: 9.
		Checkpoint reach: #limitWritten061.
		self assert: #done equals: task observation value ].
	self assert: { 10 } equals: (self entriesOf: log).
	self assert: 10 equals: (out at: 1).
	self assert: 2 equals: (self arrivalsAt: #attempt061)
]

{ #category : #tests }
ConformanceWitnessTest >> testJointValidationCoversASuccessfulChild [
	<conforms: 'F-34.3-066'>
	| results |
	"§34.3 'joint validation of successful contributions, retained failures, and parent recovery at
	outer publication', order jointValidationSuccess (§16.7.13: 'one joint witness consistent with
	its indivisible publication event'; ADR-020 C.6): C0 reads a and succeeds, C1 reads b and
	fails, the parent's recovery reads c; at #atomicBeforeCommit an ordinary write changes a, the
	successful child's read: the commit's validation fails and the transaction retries once, then
	commits."
	results := self runJointOrder: #jointValidationSuccess writing: [ :cells | (cells at: 1) at: 1 put: 10 ].
	self assert: { { #recovered }. 2. 1 } equals: results
]

{ #category : #tests }
ConformanceWitnessTest >> testJointValidationCoversAFailedChild [
	<conforms: 'F-34.3-066'>
	| results |
	"§34.3 F-34.3-066, order jointValidationFailure (§16.7.13 'retained failed-child ... evidence';
	ADR-020 C.6, F.1): the same scenario with b — the failed child's read — written at
	#atomicBeforeCommit: the failed child's retained read fails the commit's validation and the
	transaction retries once, then commits."
	results := self runJointOrder: #jointValidationFailure writing: [ :cells | (cells at: 2) at: 1 put: 20 ].
	self assert: { { #recovered }. 2. 1 } equals: results
]

{ #category : #tests }
ConformanceWitnessTest >> testJointValidationCoversTheParentsRecovery [
	<conforms: 'F-34.3-066'>
	| results |
	"§34.3 F-34.3-066, order jointValidationRecovery (§16.7.13 'parent recovery decisions'; ADR-020
	C.6): the same scenario with c — the recovery's read — written at #atomicBeforeCommit: the
	parent's own retained read fails the commit's validation and the transaction retries once,
	then commits."
	results := self runJointOrder: #jointValidationRecovery writing: [ :cells | (cells at: 3) at: 1 put: 30 ].
	self assert: { { #recovered }. 2. 1 } equals: results
]

{ #category : #tests }
ConformanceWitnessTest >> testAContradictedSummaryReexecutesTheCandidate [
	<conforms: 'F-34.3-058'>
	| x out log script |
	"§34.3 'a summary recorded before a dependent read, then contradicted by the actual
	predecessor', order summaryContradicted (§16.7.5 'Prior recording', 'Stable interpretation';
	§16.7.7; ADR-020 C.3, D.2, D.5, E.1; M6b): C0 is held at #c0Named058 until C1, run ahead as a
	candidate, has completed. C1's start fixes C0's implicit summary — the notes record that C1
	started and read x (0) before C0 wrote anything —; C0 then writes x := 5 and is established. At
	C1's turn its witness (x, 0) meets C0's 5 in the delta: C1 is discarded and re-executed as the
	head (#childInvalidated), reads 5 and is established. The result follows C0's x, and the first
	execution left nothing but its notes: its write of 0 never reached the committed cell."
	self skipUnlessAhead: 1.
	x := self newCell: 0.
	out := self newCell: nil.
	log := self newLog.
	script := ScheduleScript named: #summaryContradicted.
	script checkpoint: #c0Named058 for: 'C0' occurrence: 1.
	script checkpoint: #childCompleted for: 'C1' occurrence: 1.
	script order: #childCompleted before: #c0Named058.
	script checkpoint: #childInvalidated for: 'parent058' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceWitnessTest summaryIn: 'parent058' x: x out: out log: log ].
		self assert: #done equals: task observation value ].
	self assert: { 5 } equals: (self entriesOf: log).
	self assert: 5 equals: (out at: 1).
	self assert: #(#'c1Read058 0' #'c1Read058 5') asArray equals: (self notesBeginningWith: 'c1Read058 ').
	self assertPassOf: #c1Starts058 occurrence: 1 before: #'c1Read058 0' occurrence: 1.
	self assertPassOf: #'c1Read058 0' occurrence: 1 before: #c0Wrote058 occurrence: 1.
	self assertPassOf: #c0Wrote058 occurrence: 1 before: #childInvalidated occurrence: 1.
	self assertPassOf: #childInvalidated occurrence: 1 before: #'c1Read058 5' occurrence: 1
]

{ #category : #callbacks }
ConformanceWitnessTest class >> counterMemberAt: anInteger on: anObject [
	"§3.4.1's example: C0 writes 1 into the counter, C1 reads it."
	| value |
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [
		Checkpoint reach: #c0Writes461.
		anObject at: 1 put: 1.
		^ #written ].
	value := anObject at: 1.
	ConformanceClosedChildCase note: 'c1Read461 ' , value printString.
	^ value
]

{ #category : #tasks }
ConformanceWitnessTest class >> counterIn: aRole region: aSharedRegion log: aLog [
	"The transaction of F-34.3-460 and F-34.3-461: it allocates a counter in aSharedRegion, leaves the
	selection and passes the counter to two ordered members. It logs their answers and the counter's
	published value."
	| outcome |
	ConformanceClosedChildCase named: aRole.
	outcome := Transaction atomic: [
		| counter answers |
		ConformanceClosedChildCase note: #attempt461.
		counter := aSharedRegion allocateDuring: [ Array with: 0 ].
		answers := #(0 1) parallelCollect: [ :i | ConformanceWitnessTest counterMemberAt: i on: counter ].
		{ answers at: 1. answers at: 2. counter } ].
	ConformanceClosedChildCase logEntry: (outcome at: 1) in: aLog.
	ConformanceClosedChildCase logEntry: (outcome at: 2) in: aLog.
	ConformanceClosedChildCase logEntry: ((outcome at: 3) at: 1) in: aLog.
	^ #done
]

{ #category : #tests }
ConformanceWitnessTest >> testALaterMemberReadsAnObjectTheTransactionAllocated [
	<conforms: 'F-34.3-460'>
	| log |
	"§34.3 'a transaction allocating an object in a shared region and passing it to two ordered closed
	children, the later child reading the earlier child's accepted write (§3.4.1)': 'Not globally
	published does not mean private to one child'."
	log := self newLog.
	ConformanceWitnessTest counterIn: 'parent460' region: SharedRegion create log: log.
	self assert: #(#written 1 1) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceWitnessTest >> testACandidatesReadOfAnUnpublishedObjectIsDiscarded [
	<conforms: 'F-34.3-461'>
	| log script |
	"§34.3 'in the same arrangement, a candidate for the later child that read the object's initial
	contents being discarded, although no execution outside the transaction can reach the object'
	(§3.4.1 'C_1 cannot establish a read of the slot's initial 0, even if it ran first physically'),
	order candidateReadsAnUnpublishedObject: C0 writes only once C1, run ahead, has read 0. C1 runs
	again and answers 1; the transaction has one attempt."
	self skipUnlessAhead: 1.
	log := self newLog.
	script := ScheduleScript named: #candidateReadsAnUnpublishedObject.
	script checkpoint: #c0Writes461 for: 'C0' occurrence: 1.
	script checkpoint: #'c1Read461 0' for: 'C1' occurrence: 1.
	script order: #'c1Read461 0' before: #c0Writes461.
	self runSchedule: script during: [
		| region task |
		region := SharedRegion create.
		task := Task execute: [ ConformanceWitnessTest counterIn: 'parent461' region: region log: log ].
		self assert: #done equals: task observation value ].
	self assert: #(#written 1 1) asArray equals: (self entriesOf: log).
	self assert: #(#'c1Read461 0' #'c1Read461 1') asArray equals: (self notesBeginningWith: 'c1Read461 ').
	self assert: 1 equals: (self arrivalsAt: #attempt461)
]
