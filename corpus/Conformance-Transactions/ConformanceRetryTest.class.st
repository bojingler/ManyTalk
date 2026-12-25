"The retry and conflict rows of §34.3 (spec §16.3, §16.5, §17.2–17.3, §8.7; ADR-019 B.6, B.9,
C.3, D.3–D.5, P, Q.1): cancellation during retry (F-34.3-009, orders cancelDuringRetry and
cancelBeforeConflict), internal conflict recovery that no other execution notices (F-34.3-090,
order conflictRecoveryIsSilent), cancellation delivered at the retry point or in the retried
body, with ensure: blocks (F-34.3-195, orders cancelAtRetryPoint and cancelInRetriedBody), and
another process's write standing after an abort — over a shared cell (R-17.2-02, order
otherWriterBeforeAbort) and for a child's snapshot of a lexical cell. Each attempt a script
holds runs in a task named after its role, whose body is a class-side method of this class; the
scripts bind the runtime-internal checkpoints #atomicEntered, #atomicBeforeCommit,
#atomicCommitted and #atomicRetrying by occurrence, since a retried attempt arrives at them
again (ADR-018 I). Written by WS-D5 in round 1; the lexical leg of R-17.2-02 runs since
WS-T1.1, every scripted order since WS-T1.2 (TL2 over SharedStorage cells inside attempts and
the retry), which made the attempts that a commit must retry write the cell they read: a
read-only attempt commits at its read version without validation (ADR-019 D.5). M6 adds
F-34.3-090's leg over a transaction-local grant (ADR-020 R.3), order
conflictRecoveryAcrossALocalGrant: a second transaction meeting a member's grant retries, waits
and commits, silently; WS-D6 wrote it in M6's round 1, skipping until WS-F4.1 and WS-A10.2 had
merged, and it runs since WS-A10.2."
Class {
	#name : #ConformanceRetryTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #tasks }
ConformanceRetryTest class >> readCell: aCell thenWriteOwnedLog: aLog named: aString [
	"F-34.3-009's task: an attempt that reads aCell, writes it back — a read-modify-write, so that
	its commit validates the read: a read-only attempt commits at its read version without
	validation, serialized before a later write, and would not retry (ADR-019 D.5) — and writes
	owned state — an Array and an outer var cell —; the outer ensure: block, which runs below the
	boundary, logs what that state is once the transaction is left."
	| owned var count |
	Processor activeProcess name: aString.
	owned := Array with: #entry.
	count := 0.
	[ Transaction atomic: [
		aCell at: 1 put: (aCell at: 1).
		owned at: 1 put: #tentative.
		count := count + 1 ] ]
		ensure: [
			ConformanceTransactionCase logEntry: (owned at: 1) in: aLog.
			ConformanceTransactionCase logEntry: count in: aLog ].
	^ #committed
]

{ #category : #tasks }
ConformanceRetryTest class >> incrementCell: aCell log: aLog named: aString [
	"F-34.3-090's tasks: increment aCell inside Transaction atomic:. A handler inside the
	transaction notes any exception it sees (#exception090, a note that survives a rollback) and
	passes it on; one around the transaction answers #exception instead of #committed. The task
	logs its outcome after the transaction. The task named second090 begins only once the script
	lets it (#secondStarts090)."
	| outcome |
	Processor activeProcess name: aString.
	Checkpoint reach: #secondStarts090.
	outcome := [ Transaction atomic: [
			[ aCell at: 1 put: (aCell at: 1) + 1 ]
				on: Exception
				do: [ :e |
					ConformanceTransactionCase note: #exception090.
					e pass ] ].
		#committed ]
		on: Exception
		do: [ :e | e return: #exception ].
	ConformanceTransactionCase logEntry: outcome in: aLog.
	^ outcome
]

{ #category : #tasks }
ConformanceRetryTest class >> retryInsideProtectedBlockReading: aCell log: aLog named: aString [
	"F-34.3-195's task: inside an in-scope ensure: an attempt reads aCell, writes owned state,
	arrives at #conflictPoint195, reads aCell again — which retries it at once when the test
	wrote the cell meanwhile — and arrives at #cancelPoint195. Each ensure: block notes its run;
	the inner one notes the state it finds, the outer one, below the boundary, logs it."
	| owned var count |
	Processor activeProcess name: aString.
	owned := Array with: #entry.
	count := 0.
	[ Transaction atomic: [
		[ aCell at: 1.
		  owned at: 1 put: #tentative.
		  count := count + 1.
		  Checkpoint reach: #conflictPoint195.
		  aCell at: 1.
		  Checkpoint reach: #cancelPoint195 ]
			ensure: [
				ConformanceTransactionCase note: #innerEnsure195.
				ConformanceTransactionCase note: 'innerSaw195 ' , (owned at: 1) printString , ' ' , count printString ] ] ]
		ensure: [
			ConformanceTransactionCase note: #outerEnsure195.
			ConformanceTransactionCase logEntry: (owned at: 1) in: aLog.
			ConformanceTransactionCase logEntry: count in: aLog ].
	^ #committed
]

{ #category : #tasks }
ConformanceRetryTest class >> writeCellThenAbort: aCell log: aLog [
	"R-17.2-02's task (role attempt198): an attempt reads aCell, writes it, is held at #held198
	and signals an Error carrying what it read; the task logs the handler's text and the cell."
	| seen |
	Processor activeProcess name: 'attempt198'.
	seen := [ Transaction atomic: [
			| read |
			read := aCell at: 1.
			aCell at: 1 put: read + 100.
			Checkpoint reach: #held198.
			Error signal: read printString ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	ConformanceTransactionCase logEntry: seen in: aLog.
	ConformanceTransactionCase logEntry: (aCell at: 1) in: aLog.
	^ #aborted
]

{ #category : #tests }
ConformanceRetryTest >> testCancellationHeldAtTheRetryPointEndsTheProcess [
	<conforms: 'F-34.3-009'>
	| cell log script var task |
	"§34.3 'cancellation during retry', order cancelDuringRetry (§16.5, §17.3, §8.7; ADR-019 B.6,
	P): a task's attempt reads a shared cell, writes it back and writes owned state; held at
	#atomicBeforeCommit (its first arrival), the test writes the cell, so the commit fails
	validation (D.5), the
	attempt rolls back and arrives at #atomicRetrying, where the script holds it. The test
	cancels the task there: the retry point is a cancellation point, the request is delivered
	there, no further attempt starts (#atomicEntered once), the outer ensure: finds the entry
	state and the task ends cancelled."
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	script := ScheduleScript named: #cancelDuringRetry.
	script checkpoint: #atomicBeforeCommit for: 'attempt009a' occurrence: 1.
	script checkpoint: #atomicRetrying for: 'attempt009a' occurrence: 1.
	script checkpoint: #conflictWritten009.
	script checkpoint: #cancelRequested009.
	script order: #conflictWritten009 before: #atomicBeforeCommit.
	script order: #cancelRequested009 before: #atomicRetrying.
	self runSchedule: script during: [
		task := Task execute: [ ConformanceRetryTest readCell: cell thenWriteOwnedLog: log named: 'attempt009a' ].
		Checkpoint await: #atomicBeforeCommit.
		cell at: 1 put: #conflict.
		Checkpoint reach: #conflictWritten009.
		Checkpoint await: #atomicRetrying.
		task cancel.
		Checkpoint reach: #cancelRequested009.
		self assert: task observation awaitOutcome isCancelled ].
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: { #entry. 0 } equals: (self entriesOf: log).
	self assert: #conflict equals: (cell at: 1)
]

{ #category : #tests }
ConformanceRetryTest >> testCancellationRecordedBeforeTheConflictSurvivesTheRetry [
	<conforms: 'F-34.3-009'>
	| cell log script var task |
	"§34.3 'cancellation during retry', order cancelBeforeConflict (§17.3: 'Retry does not erase
	independently delivered cancellation'; ADR-019 B.6, C.4): the task's attempt is held at
	#atomicBeforeCommit; the test cancels the task and only then writes the cell the attempt
	read. The request is not snapshot data, so the rollback after the failed commit does not
	erase it: no further attempt starts (#atomicEntered once), the outer ensure: finds the entry
	state and the task ends cancelled. Whether the hold at #atomicBeforeCommit is itself a
	cancellation point is the runtime's (ADR-019 P names #atomicRetrying one): either the
	request is delivered there or at the retry point, and in neither case does a second attempt
	run. As built (WS-T1.2) a hold of the boundary frame is no cancellation point — the request
	wakes the held process, which holds again —, so the request is delivered at #atomicRetrying."
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	script := ScheduleScript named: #cancelBeforeConflict.
	script checkpoint: #atomicBeforeCommit for: 'attempt009b' occurrence: 1.
	script checkpoint: #conflictWritten009.
	script order: #conflictWritten009 before: #atomicBeforeCommit.
	self runSchedule: script during: [
		task := Task execute: [ ConformanceRetryTest readCell: cell thenWriteOwnedLog: log named: 'attempt009b' ].
		Checkpoint await: #atomicBeforeCommit.
		task cancel.
		cell at: 1 put: #conflict.
		Checkpoint reach: #conflictWritten009.
		self assert: task observation awaitOutcome isCancelled ].
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: { #entry. 0 } equals: (self entriesOf: log).
	self assert: #conflict equals: (cell at: 1)
]

{ #category : #tests }
ConformanceRetryTest >> testConflictRecoveryIsSilent [
	<conforms: 'F-34.3-090'>
	| cell firstLog secondLog script var first var second |
	"§34.3 'internal conflict recovery producing no application exception, cancellation, or
	conflict callback in another execution', order conflictRecoveryIsSilent (§16.5, §4.16.6;
	ADR-019 B.6, B.9, D.5): two tasks increment one shared cell inside Transaction atomic:. The
	first is held at #atomicBeforeCommit after its read and write; only then does the second
	begin, and it commits (#atomicCommitted); the first, released, fails validation and retries —
	its body runs a second time, the script's declared second #atomicEntered — and commits. Both
	increments land; neither task saw an exception, inside or around its transaction; neither
	was cancelled — both completed with #committed —; nothing of the first one's recovery reached
	the second. Only the diagnostics' #atomicRetrying shows the retry."
	cell := SharedStorage size: 1 initial: 0.
	firstLog := self newLog.
	secondLog := self newLog.
	script := ScheduleScript named: #conflictRecoveryIsSilent.
	script checkpoint: #atomicBeforeCommit for: 'first090' occurrence: 1.
	script checkpoint: #secondStarts090 for: 'second090'.
	script checkpoint: #atomicCommitted for: 'second090' occurrence: 1.
	script checkpoint: #atomicEntered for: 'first090' occurrence: 2.
	script order: #atomicBeforeCommit before: #secondStarts090.
	script order: #atomicCommitted before: #atomicBeforeCommit.
	self runSchedule: script during: [
		first := Task execute: [ ConformanceRetryTest incrementCell: cell log: firstLog named: 'first090' ].
		second := Task execute: [ ConformanceRetryTest incrementCell: cell log: secondLog named: 'second090' ].
		self assert: #committed equals: first observation value.
		self assert: #committed equals: second observation value ].
	self assert: 2 equals: (cell at: 1).
	self assert: { #committed } equals: (self entriesOf: firstLog).
	self assert: { #committed } equals: (self entriesOf: secondLog).
	self assert: 0 equals: (self arrivalsAt: #exception090).
	self assert: 3 equals: (self arrivalsAt: #atomicEntered).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #tests }
ConformanceRetryTest >> testConflictRecoveryAcrossALocalGrantIsSilent [
	<conforms: 'F-34.3-090'>
	| control storage plan log script var answers |
	"§34.3 'internal conflict recovery producing no application exception, cancellation, or
	conflict callback in another execution', the leg over a transaction-local grant (ADR-020 R.3,
	I.4, I.5; §4.16.6, §16.5), order conflictRecoveryAcrossALocalGrant: inside the test process's
	transaction one member holds an exclusive transaction-local grant of a SharedStorage, notes
	#memberHolds090 and is held at #memberResumes090. A second transaction, a task's, then
	increments the storage's cell: it meets the grant of another transaction, which dooms its own
	attempt — not the holder —, retries (#atomicRetrying) and waits at its retry point for the
	grant's return; only then is the member released. The member is established, its grant
	returned, and the second transaction's retried attempt (its second #atomicEntered) commits.
	Neither transaction saw an exception inside or around it, neither was cancelled, both
	completed, and the increment landed once. Written by WS-D6's round 1 (ADR-020 R.3); it skipped
	until WS-F4.1 and WS-A10.2 (a plan's grants inside an attempt) had merged."
	control := SharedStorage managedSize: 1 initial: 0.
	storage := control readWrite.
	plan := BorrowRequest exclusiveEach: { control footprint }.
	log := self newLog.
	script := ScheduleScript named: #conflictRecoveryAcrossALocalGrant.
	script checkpoint: #memberHolds090 for: 'member090' occurrence: 1.
	script checkpoint: #secondStarts090 for: 'second090b'.
	script order: #memberHolds090 before: #secondStarts090.
	script checkpoint: #atomicRetrying for: 'second090b' occurrence: 1.
	script checkpoint: #memberResumes090 for: 'member090' occurrence: 1.
	script order: #atomicRetrying before: #memberResumes090.
	script checkpoint: #atomicEntered for: 'second090b' occurrence: 2.
	self runSchedule: script during: [
		| second |
		second := Task execute: [ ConformanceRetryTest incrementCell: storage log: log named: 'second090b' ].
		answers := [ Transaction atomic: [
				[ #(1) parallelCollect: [ :i |
						Processor activeProcess name: 'member090'.
						ConformanceTransactionCase note: #memberHolds090.
						Checkpoint reach: #memberResumes090.
						storage at: 1 ]
					under: plan ]
					on: Exception
					do: [ :e |
						ConformanceTransactionCase note: #exception090.
						e pass ] ] ]
			on: Exception
			do: [ :e | e return: #exception ].
		self assert: #committed equals: second observation value ].
	self assert: #(0) asArray equals: answers.
	self assert: 1 equals: (storage at: 1).
	self assert: { #committed } equals: (self entriesOf: log).
	self assert: 0 equals: (self arrivalsAt: #exception090)
]

{ #category : #tests }
ConformanceRetryTest >> testCancellationAtTheRetryPointRunsOnlyTheOuterEnsure [
	<conforms: 'F-34.3-195'>
	| cell log script var task |
	"§34.3 'cancellation delivered during transaction retry, with ensure: blocks (pinning the
	§16.5 asymmetry)', order cancelAtRetryPoint (§16.5: internal recovery 'does not itself run
	application ensure: blocks'; ADR-019 B.6, P, Q.5): inside an in-scope ensure:, a task's
	attempt reads a shared cell and is held at #conflictPoint195 (its first arrival) while the
	test writes the cell; released, it reads the cell again, the read-version extension fails
	(D.3) and the attempt retries from inside the protected block, its ensure: block never run.
	The script holds it at #atomicRetrying, where the test cancels it: the cancellation ends the
	process at the retry point, at the entry state, without a further attempt, and only the
	outer ensure: runs. Every ensure: notes its run — a checkpoint arrival, which no rollback
	removes."
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	script := ScheduleScript named: #cancelAtRetryPoint.
	script checkpoint: #conflictPoint195 for: 'attempt195a' occurrence: 1.
	script checkpoint: #atomicRetrying for: 'attempt195a' occurrence: 1.
	script checkpoint: #conflictWritten195.
	script checkpoint: #cancelRequested195.
	script order: #conflictWritten195 before: #conflictPoint195.
	script order: #cancelRequested195 before: #atomicRetrying.
	self runSchedule: script during: [
		task := Task execute: [ ConformanceRetryTest retryInsideProtectedBlockReading: cell log: log named: 'attempt195a' ].
		Checkpoint await: #conflictPoint195.
		cell at: 1 put: 1.
		Checkpoint reach: #conflictWritten195.
		Checkpoint await: #atomicRetrying.
		task cancel.
		Checkpoint reach: #cancelRequested195.
		self assert: task observation awaitOutcome isCancelled ].
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: 0 equals: (self arrivalsAt: #innerEnsure195).
	self assert: 1 equals: (self arrivalsAt: #outerEnsure195).
	self assert: { #entry. 0 } equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRetryTest >> testCancellationInTheRetriedBodyRunsItsEnsureOnce [
	<conforms: 'F-34.3-195'>
	| cell log script var task trace |
	"§34.3 'cancellation delivered during transaction retry, with ensure: blocks', order
	cancelInRetriedBody (§16.5, §17.5, §8.7; ADR-019 B.6, B.7): the first attempt retries from
	inside its protected block as in order cancelAtRetryPoint — its ensure: never runs —; the
	second attempt is held at #cancelPoint195 (the role's first arrival there) and the test
	cancels it: the cancellation is delivered inside the second attempt's body, so its in-scope
	ensure: block runs once, tentatively, finding the attempt's writes; the boundary then rolls
	back, and the outer ensure:, which runs after the restore, finds the entry state."
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	script := ScheduleScript named: #cancelInRetriedBody.
	script checkpoint: #conflictPoint195 for: 'attempt195b' occurrence: 1.
	script checkpoint: #cancelPoint195 for: 'attempt195b' occurrence: 1.
	script checkpoint: #conflictWritten195.
	script checkpoint: #cancelRequested195.
	script order: #conflictWritten195 before: #conflictPoint195.
	script order: #cancelRequested195 before: #cancelPoint195.
	script checkpoint: #atomicRetrying for: 'attempt195b' occurrence: 1.
	self runSchedule: script during: [
		task := Task execute: [ ConformanceRetryTest retryInsideProtectedBlockReading: cell log: log named: 'attempt195b' ].
		Checkpoint await: #conflictPoint195.
		cell at: 1 put: 1.
		Checkpoint reach: #conflictWritten195.
		Checkpoint await: #cancelPoint195.
		task cancel.
		Checkpoint reach: #cancelRequested195.
		self assert: task observation awaitOutcome isCancelled ].
	trace := self trace.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: 1 equals: (self arrivalsAt: #innerEnsure195).
	self assert: { #'innerSaw195 #tentative 1' } equals: (self notesBeginningWith: 'innerSaw195').
	self assert: 1 equals: (self arrivalsAt: #outerEnsure195).
	self assert: (trace indexOf: #innerEnsure195) < (trace indexOf: #outerEnsure195).
	self assert: { #entry. 0 } equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRetryTest >> testAnotherWritersValueStandsAfterAnAbort [
	<conforms: 'R-17.2-02'>
	| cell log script var task |
	"§17.2's no-physical-snapshot rule over a shared cell (F-34.3-198 asks the same of a live
	shared lexical binding, which ManyTalk does not provide), order otherWriterBeforeAbort (§17.2:
	rollback 'must not overwrite another process's valid changes by restoring an old physical
	snapshot'; ADR-019 C.3, D.4): a task's attempt reads a shared cell (1), writes it (101) and is
	held at #held198; the test writes the cell (7) and releases it; the attempt signals an Error and
	aborts. An attempt's shared writes wait in its redo buffer, so the abort writes nothing: the
	test's value stands, and the task's handler got the value its attempt had read."
	cell := SharedStorage size: 1 initial: 1.
	log := self newLog.
	script := ScheduleScript named: #otherWriterBeforeAbort.
	script checkpoint: #held198 for: 'attempt198' occurrence: 1.
	script checkpoint: #otherWrote198.
	script order: #otherWrote198 before: #held198.
	self runSchedule: script during: [
		task := Task execute: [ ConformanceRetryTest writeCellThenAbort: cell log: log ].
		Checkpoint await: #held198.
		cell at: 1 put: 7.
		Checkpoint reach: #otherWrote198.
		self assert: #aborted equals: task observation value ].
	self assert: 7 equals: (cell at: 1).
	self assert: { '1'. 7 } equals: (self entriesOf: log).
	self assert: 1 equals: (self arrivalsAt: #atomicEntered)
]

{ #category : #tests }
ConformanceRetryTest >> testAChildsSnapshotIsUntouchedByTheParentsAbort [
	<conforms: 'R-17.2-02'>
	| var count child seen |
	"The no-physical-snapshot rule for lexical state (§17.2, §6.8.5; ADR-019 C.3: a lexical
	cell is never shared by two processes — captures are snapshots): a future snapshots this
	method's var cell count (5); once the method's attempt has written count (100), the child
	increments its own copy; then the attempt aborts. The abort restores the method's cell from
	the undo log and touches nobody else's storage: the handler and the code after it find 5, and
	the child's copy keeps the child's write (6)."
	count := 5.
	child := [
		Checkpoint await: #parentWrote198.
		count := count + 1.
		Checkpoint reach: #childWrote198.
		count ] futureUnder: #(count).
	seen := [ Transaction atomic: [
			count := 100.
			Checkpoint reach: #parentWrote198.
			Checkpoint await: #childWrote198.
			Error signal: count printString ] ]
		on: Error
		do: [ :e | e return: { e messageText. count } ].
	self assert: { '100'. 5 } equals: seen.
	self assert: 5 equals: count.
	self assert: 6 equals: child value
]

{ #category : #support }
ConformanceRetryTest class >> writeSlot: aNumber of: anArray times: aCount noting: aFlag [
	"A transaction that is older than whatever begins once aFlag is set, and that comes to its commit
	after aCount writes to one slot."
	aFlag at: 1 put: 1.
	Transaction atomic: [ 1 to: aCount do: [ :i | anArray at: aNumber put: i ] ].
	^ #ok
]

{ #category : #support }
ConformanceRetryTest class >> manySlots [
	"How many slots the large transactions write: so many that others meet the commit while it holds
	them. Not more, because of the check's leg on the reference executor with --low-latency and the
	verifier of the local spaces (MANYTALK_LOCAL_VERIFY, ADR-037 H): with a single worker the verifier
	reads the whole shared space at each collection of a local space, and the longer the large
	transaction runs, the more collections there are.

	What so few slots do not show: a commit that searches the list of its locks for each write, together
	with a wait for a hold that ends after some time, made others fail from some 250,000 slots on. Such
	a bound on the wait alone (2^20 yields) goes unnoticed here, and did with 400,000 slots as well.
	Tests of their own in mt-authority cover both: many_writes_over_few_stripes_lock_each_once... and
	every_access_waits_for_a_commits_hold_however_long_it_lasts (ADR-019 D.5, D.6)."
	^ 25000
]

{ #category : #support }
ConformanceRetryTest class >> write: aNumber slotsOf: anArray [
	"One transaction that writes the first aNumber slots, whose commit takes that long."
	Transaction atomic: [ 1 to: aNumber do: [ :i | anArray at: i put: 0 ] ].
	^ #ok
]

{ #category : #support }
ConformanceRetryTest class >> accessForEver: aNumber of: anArray [
	"Read the slot, write it, or write it in a transaction, by what aNumber leaves, until cancelled."
	[ | kind |
		kind := aNumber \\ 3.
		kind = 0 ifTrue: [ anArray at: aNumber put: 0 ].
		kind = 1 ifTrue: [ anArray at: aNumber ].
		kind = 2 ifTrue: [ Transaction atomic: [ anArray at: aNumber put: 0 ] ].
		Processor yield.
		true ] whileTrue
]

{ #category : #tests }
ConformanceRetryTest >> testOthersWaitForTheCommitOfALargeTransaction [
	"§3.4, §16.3: what a transaction wrote becomes visible in one step, and with many writes the step is
	long. Whoever meets it goes on afterwards: an ordinary read and an ordinary write of a slot that the
	transaction wrote, small transactions that read one or write one, and older transactions that come
	to their own commit meanwhile, which have to wait for a younger one's. None of them fails (ADR-019
	D.6)."
	| size slots done others |
	size := ConformanceRetryTest manySlots.
	slots := SharedRegion create allocateDuring: [ Array new: size withAll: 0 ].
	done := self newFlag.
	others := OrderedCollection new.
	others
		add: (Task execute: [ [ (done at: 1) = 0 ] whileTrue: [ slots at: 1. Processor yield ]. #ok ]);
		add: (Task execute: [ [ (done at: 1) = 0 ] whileTrue: [ slots at: 2 put: 0. Processor yield ]. #ok ]);
		add: (Task execute: [
			[ (done at: 1) = 0 ] whileTrue: [
				Transaction atomic: [ slots at: 3 ].
				Processor yield ].
			#ok ]);
		add: (Task execute: [
			[ (done at: 1) = 0 ] whileTrue: [
				Transaction atomic: [ slots at: 4 put: 0 ].
				Processor yield ].
			#ok ]).
	"The older ones write from an eighth to one and a half times as often as the large one, so that on a
	machine of any speed some of them end while it commits."
	11 to: 22 do: [ :k | | began |
		began := self newFlag.
		others add: (Task execute: [
			ConformanceRetryTest writeSlot: k of: slots times: size // 8 * (k - 10) noting: began ]).
		ConformanceTransactionCase waitForFlag: began ].
	ConformanceRetryTest write: size slotsOf: slots.
	done at: 1 put: 1.
	others do: [ :each | self assert: #ok equals: each observation value ].
	self assert: 0 equals: (slots at: size)
]

{ #category : #support }
ConformanceRetryTest class >> writeSlot: aNumber of: anArray until: aFlag [
	"Small transactions that write the slot without having read it. Answer the most attempts that one of
	them lost."
	| var most |
	Processor activeProcess name: 'small' , aNumber printString.
	most := 0.
	[ (aFlag at: 1) = 0 ] whileTrue: [ | lost |
		lost := Transaction atomic: [
			anArray at: aNumber put: 0.
			ConformanceProgressTest discards ].
		most := most max: lost.
		Processor yield ].
	^ most
]

{ #category : #tests }
ConformanceRetryTest >> testASmallTransactionLosesFewAttemptsToALargeCommit [
	"§16.8.2: a small transaction writes one slot that a large one writes, too, over and over. Its commit
	gives way to the large one, which is older, and is tried again when that one has ended. So one large
	commit costs it one attempt. Tried again at once it lost 32 of them to a single commit of 300,000
	slots, ran alone then, and all others stood still until the large one was over (ADR-019 B.9). This
	test is a small one; `one_hold_costs_a_transaction_one_attempt_however_long_it_lasts` in
	mt-authority keeps the hold for as long as it takes."
	| size slots done small |
	size := ConformanceRetryTest manySlots.
	slots := SharedRegion create allocateDuring: [ Array new: size withAll: 0 ].
	done := self newFlag.
	small := (3 to: 4) collect: [ :k |
		Task execute: [ ConformanceRetryTest writeSlot: k of: slots until: done ] ].
	10 timesRepeat: [ ConformanceRetryTest write: size slotsOf: slots ].
	done at: 1 put: 1.
	small do: [ :each | self assert: each observation value < 16 ]
]

{ #category : #tests }
ConformanceRetryTest >> testACancelledProcessThatWaitsForALargeCommitEnds [
	"§8.2: a process that waits for a large commit is cancelled like any other. The request is delivered
	at its next scheduling safe point, which comes after the access. Twenty processes read, write or
	commit without an end, and are cancelled one by one while the large transaction runs. Writes to an
	Array of the test's own fill the time between two of them, since the large commit holds up every
	access to a shared one."
	| size slots workers large own |
	size := ConformanceRetryTest manySlots.
	slots := SharedRegion create allocateDuring: [ Array new: size withAll: 0 ].
	workers := (1 to: 20) collect: [ :k |
		Task execute: [ ConformanceRetryTest accessForEver: k of: slots ] ].
	large := Task execute: [ ConformanceRetryTest write: size slotsOf: slots ].
	own := Array new: 1.
	workers do: [ :each |
		1 to: size // 4 do: [ :i | own at: 1 put: i ].
		each cancel ].
	self assert: #ok equals: large observation value.
	workers do: [ :each | self assert: each awaitOutcome isCancelled ].
	self assert: 0 equals: (slots at: size)
]
