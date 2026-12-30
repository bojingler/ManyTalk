"The rollback-coverage rows of §34.3 (spec §16.2, §17.1–17.4, §2.5, §3.4.1; ADR-019 C, Q.1):
transactional lexical and owned mutation followed by abort (F-34.3-002), hashes observed before
publication, across a commit, an abort and a retry (F-34.3-008), reflection across rollback
(F-34.3-010), the allocation domain restored when an exception crosses the boundary, when the
attempt is cancelled and when it retries (F-34.3-014, the retry scripted: order
allocationDomainAcrossRetry), and §17.2's example — success leaves 1, a final abort 0, every
forced retry starts from 0 (R-17.2-01, the retries scripted: order retryRestartsFromZero). The name that a
process gives itself is no part of what an abort takes back (§4.9; F-34.3-906).
Tasks whose attempts a script holds or the test cancels run class-side methods of this class and
report through notes and logs (ConformanceTransactionCase). Written by WS-D5 in round 1: the
commit, abort and cancellation legs run since WS-T1.1 (attempts over owner-only state), the
retry legs since WS-T1.2 with WS-T2.1 (retries over SharedStorage cells)."
Class {
	#name : #ConformanceRollbackTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #tasks }
ConformanceRollbackTest class >> noteHashesAcrossRetryPolling: aFlag log: aLog [
	"F-34.3-008's task: an attempt that reads aFlag, allocates eight objects, notes their hashes
	and the hash of an object allocated before the transaction, and polls aFlag; the test's write
	of aFlag retries it once. After the commit the task logs the same two notes for what it kept."
	| pre var kept |
	pre := Array new: 1.
	Transaction atomic: [
		| objects |
		aFlag at: 1.
		objects := (1 to: 8) collect: [ :i | Array with: i ].
		ConformanceTransactionCase note: 'fresh008' , (ConformanceTransactionCase hashesOf: objects).
		ConformanceTransactionCase note: 'pre008 ' , pre identityHash printString.
		ConformanceTransactionCase waitForFlag: aFlag.
		kept := objects ].
	ConformanceTransactionCase logEntry: ('fresh008' , (ConformanceTransactionCase hashesOf: kept)) asSymbol in: aLog.
	ConformanceTransactionCase logEntry: ('pre008 ' , pre identityHash printString) asSymbol in: aLog.
	^ #committed
]

{ #category : #tasks }
ConformanceRollbackTest class >> selectInAttemptUntilCancelledLog: aLog [
	"F-34.3-014's cancelled task: region1 selected around a transaction whose attempt selects
	region2 and spins until cancelled; the outer ensure: block, which runs below the boundary
	after the rollback, logs whether region1 is selected."
	| region1 region2 |
	region1 := OwnedRegion create.
	region2 := OwnedRegion create.
	region1 allocateDuring: [
		[ Transaction atomic: [
				region2 allocateDuring: [
					ConformanceTransactionCase note: #spinning014.
					ConformanceTransactionCase spinUntilCancelled ] ] ]
			ensure: [ ConformanceTransactionCase logEntry: AllocationDomain current == region1 control in: aLog ] ]
]

{ #category : #tasks }
ConformanceRollbackTest class >> retryUnderTwoRegionsReading: aCell log: aLog [
	"F-34.3-014's retried task (role attempt014): under region1 allocateDuring:, an attempt notes
	the domain it starts in, reads aCell, selects region2, is held at #selected014 and reads aCell
	again; after the transaction the task logs whether region1 is selected, and after
	allocateDuring: whether the default domain is."
	| region1 region2 |
	Processor activeProcess name: 'attempt014'.
	region1 := OwnedRegion create.
	region2 := OwnedRegion create.
	region1 allocateDuring: [
		Transaction atomic: [
			ConformanceTransactionCase note: (AllocationDomain current == region1 control
				ifTrue: [ #start014InRegion1 ]
				ifFalse: [ #start014Elsewhere ]).
			aCell at: 1.
			region2 allocateDuring: [
				Checkpoint reach: #selected014.
				aCell at: 1 ] ].
		ConformanceTransactionCase logEntry: AllocationDomain current == region1 control in: aLog ].
	ConformanceTransactionCase logEntry: AllocationDomain current isNil in: aLog.
	^ #committed
]

{ #category : #tasks }
ConformanceRollbackTest class >> incrementOuterAndShared: aCounter log: aLog [
	"R-17.2-01's task (role attempt172), §17.2's example over a SharedStorage counter: attempts
	:= 0, then Transaction atomic: [ attempts := attempts + 1. counter increment ], each attempt
	noting the value attempts reached and arriving at #counterRead172 after it read the counter.
	After the commit the task logs attempts."
	| var attempts |
	Processor activeProcess name: 'attempt172'.
	attempts := 0.
	Transaction atomic: [
		| seen |
		attempts := attempts + 1.
		ConformanceTransactionCase note: (attempts = 1
			ifTrue: [ #attempts172One ]
			ifFalse: [ #attempts172More ]).
		seen := aCounter at: 1.
		Checkpoint reach: #counterRead172.
		aCounter at: 1 put: seen + 1 ].
	ConformanceTransactionCase logEntry: attempts in: aLog.
	^ #committed
]

{ #category : #tests }
ConformanceRollbackTest >> testLexicalAndOwnedMutationAbortedByAnError [
	<conforms: 'F-34.3-002'>
	| var count owned observed |
	"§34.3 'transactional lexical mutation followed by abort' (§17.2, §16.2, §17.5, §18.2; ADR-019
	C.2, C.3, L.4): inside Transaction atomic: the block assigns an outer var cell and writes an
	owned Array that existed before the transaction, then signals an Error no handler inside
	accepts. The transaction aborts: the outside handler receives the reconstruction — an Error
	whose text tells what the attempt saw, so the writes did happen tentatively — and, running
	only after the receiving domain's state was restored, reads the cell and the Array at their
	entry values, as the code after it does. The same writes in a transaction that commits are
	kept."
	count := 0.
	owned := Array with: #entry with: #entry.
	observed := [ Transaction atomic: [
			count := count + 1.
			owned at: 1 put: #tentative.
			owned at: 2 put: count.
			Error signal: 'saw ' , count printString , ' ' , (owned at: 1) printString ] ]
		on: Error
		do: [ :e | e return: { e class. e messageText. count. owned at: 1. owned at: 2 } ].
	self assert: Error equals: (observed at: 1).
	self assert: 'saw 1 #tentative' equals: (observed at: 2).
	self assert: 0 equals: (observed at: 3).
	self assert: #entry equals: (observed at: 4).
	self assert: #entry equals: (observed at: 5).
	self assert: 0 equals: count.
	self assert: { #entry. #entry } equals: owned.
	Transaction atomic: [
		count := count + 1.
		owned at: 1 put: #committed ].
	self assert: 1 equals: count.
	self assert: #committed equals: (owned at: 1)
]

{ #category : #tests }
ConformanceRollbackTest >> testHashesObservedInsideAnAttemptAreKeptByTheCommit [
	<conforms: 'F-34.3-008'>
	| pre preHash var fresh var hashes var set abortedHash |
	"§34.3 'hashes observed before publication' (§2.5, §16.1; ADR-019 C.7): an identity hash is
	assigned at allocation and never changes, so a hash observed inside an attempt is
	definitive. Sixteen objects allocated inside the attempt go into an IdentitySet allocated
	there too, whose placement is computed from the hashes observed before publication: after
	the commit the set answers includes: for each of them, and each answers the hash it showed
	inside. An object allocated before the transaction shows the same hash inside a committing
	attempt, inside an aborted one (the abort's message carries it) and afterwards."
	pre := Array new: 1.
	preHash := pre identityHash.
	Transaction atomic: [
		fresh := (1 to: 16) collect: [ :i | Array with: i ].
		hashes := fresh collect: [ :each | each identityHash ].
		set := IdentitySet new.
		fresh do: [ :each | set add: each ].
		pre at: 1 put: pre identityHash ].
	self assert: 16 equals: set size.
	self assert: (fresh allSatisfy: [ :each | set includes: each ]).
	self assert: hashes equals: (fresh collect: [ :each | each identityHash ]).
	self assert: preHash equals: (pre at: 1).
	abortedHash := [ Transaction atomic: [ Error signal: pre identityHash printString ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: preHash printString equals: abortedHash.
	self assert: preHash equals: pre identityHash
]

{ #category : #tests }
ConformanceRollbackTest >> testHashesSurviveARetryAndFreshObjectsAreNotReissued [
	<conforms: 'F-34.3-008'>
	| flag log task fresh pre start |
	"§34.3 'hashes observed before publication' across a retry (§2.5: a discarded attempt's
	identity reservations are consumed, never re-issued; ADR-019 C.7, B.6, Q.5): a task's attempt
	reads a shared flag, allocates eight objects, notes their hashes and the hash of an object
	the task allocated before the transaction, and polls the flag. The test sets the flag once
	the first note is there; the attempt's next read finds a version above its read view, the
	extension fails (D.3) and the attempt retries; the second attempt notes again and commits.
	The pre-attempt object noted the same hash twice; the two attempts' fresh objects noted
	different hashes — the identifiers of the discarded objects are never re-issued, which
	mt-heap's property tests prove of the identifier counter —; the objects the commit kept
	answer the second attempt's hashes. The notes and arrivals are counted from the test's own
	start (markTraceStart), so that a second run in one image counts its own alone (slice WS-K12's
	finding 2)."
	start := self markTraceStart.
	flag := self newFlag.
	log := self newLog.
	task := Task execute: [ ConformanceRollbackTest noteHashesAcrossRetryPolling: flag log: log ].
	self waitUntil: [ (self notesBeginningWith: 'fresh008' since: start) notEmpty ].
	flag at: 1 put: 1.
	self assert: #committed equals: task observation value.
	fresh := self notesBeginningWith: 'fresh008' since: start.
	pre := self notesBeginningWith: 'pre008 ' since: start.
	self assert: 2 equals: fresh size.
	self deny: (fresh at: 1) = (fresh at: 2).
	self assert: 2 equals: pre size.
	self assert: (pre at: 1) equals: (pre at: 2).
	self assert: { fresh at: 2. pre at: 1 } equals: (self entriesOf: log).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying since: start)
]

{ #category : #tests }
ConformanceRollbackTest >> testReflectiveWritesAreRolledBack [
	<conforms: 'F-34.3-010'>
	| var reflected pair var saved observed |
	"§34.3 'reflection across rollback' (§17.4; ADR-019 C.3, C.5, L.3): in an attempt that then
	aborts, instVarAt:put: writes an owned object's field, Context >> tempAt:put: — the row's
	contextTempAt:put: — writes a temporary of this method's activation, a materialised context
	older than the attempt, and thisContext, reified inside the attempt, is stored into an outer
	cell. Reflective reads inside see the tentative values, which the abort's message reports;
	after the abort the field, the temporary and the cell are back at their entry values, and no
	reference to the discarded activation survives. A return through an activation the abort
	discarded (CannotReturn) cannot be built here, since no reference into the discarded state
	survives the abort (L.3): it is an mt-interp executor test."
	reflected := #entry.
	pair := ConformanceTransactionalPair left: #entry right: #entry.
	saved := nil.
	observed := [ Transaction atomic: [
			pair instVarAt: 1 put: #tentative.
			thisContext home tempAt: 1 put: #tentative.
			saved := thisContext.
			Error signal: (pair instVarAt: 1) printString , ' ' , (thisContext home tempAt: 1) printString , ' ' , saved isNil printString ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: '#tentative #tentative false' equals: observed.
	self assert: #entry equals: reflected.
	self assert: #entry equals: (pair instVarAt: 1).
	self assert: #entry equals: pair left.
	self assert: saved isNil
]

{ #category : #tests }
ConformanceRollbackTest >> testAllocationDomainRestoredWhenAnExceptionCrosses [
	<conforms: 'F-34.3-014'>
	| region1 region2 observed |
	"§34.3 'allocation-domain restoration on exception, cancellation, and transaction retry', the
	exception leg (§17.3, §18.2; ADR-019 C.4): under region1 allocateDuring: an attempt selects
	region2 and signals an Error there. The attempt saw region2 selected; the outside handler,
	which runs after the rollback, finds region1 selected, and so does the code after it; once
	allocateDuring: has returned the process's own domain is selected again."
	region1 := OwnedRegion create.
	region2 := OwnedRegion create.
	observed := region1 allocateDuring: [
		| inHandler |
		inHandler := [ Transaction atomic: [
				region2 allocateDuring: [
					Error signal: (AllocationDomain current == region2 control) printString ] ] ]
			on: Error
			do: [ :e | e return: { e messageText. AllocationDomain current == region1 control } ].
		{ inHandler at: 1. inHandler at: 2. AllocationDomain current == region1 control } ].
	self assert: 'true' equals: (observed at: 1).
	self assert: (observed at: 2).
	self assert: (observed at: 3).
	self assert: AllocationDomain current isNil
]

{ #category : #tests }
ConformanceRollbackTest >> testAllocationDomainRestoredWhenAnAttemptIsCancelled [
	<conforms: 'F-34.3-014'>
	| log task |
	"§34.3 'allocation-domain restoration on exception, cancellation, and transaction retry', the
	cancellation leg (§8.7, §17.3, §17.5; ADR-019 B.7, C.4): a task selects region1, enters a
	transaction whose attempt selects region2 and spins; the test cancels the task. The
	cancellation is delivered inside the attempt, the boundary rolls back and continues it below,
	where the task's outer ensure: block finds region1 selected; the task ends cancelled."
	log := self newLog.
	task := Task execute: [ ConformanceRollbackTest selectInAttemptUntilCancelledLog: log ].
	self waitForArrivals: 1 at: #spinning014.
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: { true } equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRollbackTest >> testAllocationDomainRestoredAcrossARetry [
	<conforms: 'F-34.3-014'>
	<conforms: 'F-34.3-234'>
	| cell log script var task |
	"§34.3 'allocation-domain restoration on exception, cancellation, and transaction retry', the
	retry leg, order allocationDomainAcrossRetry (§17.3, §16.5; ADR-019 B.6, C.4, Q.5): under
	region1 allocateDuring: a task's attempt notes the domain it starts in, reads a shared cell,
	selects region2 and is held there at #selected014 (its first arrival); the test writes the
	cell and releases it; the attempt reads the cell again, the read-version extension fails
	(D.3) and the attempt retries with region2 selected, its frames dropped without running their
	ensure: blocks. The second attempt — the script's declared second #atomicEntered — starts with
	region1 selected (both attempts noted #start014InRegion1, none #start014Elsewhere) and
	commits; region1 is still selected after the transaction, the default domain after
	allocateDuring:."
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	script := ScheduleScript named: #allocationDomainAcrossRetry.
	script checkpoint: #selected014 for: 'attempt014' occurrence: 1.
	script checkpoint: #cellWritten014.
	script order: #cellWritten014 before: #selected014.
	script checkpoint: #atomicRetrying for: 'attempt014' occurrence: 1.
	script checkpoint: #atomicEntered for: 'attempt014' occurrence: 2.
	self runSchedule: script during: [
		task := Task execute: [ ConformanceRollbackTest retryUnderTwoRegionsReading: cell log: log ].
		Checkpoint await: #selected014.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWritten014.
		self assert: #committed equals: task observation value ].
	self assert: 2 equals: (self arrivalsAt: #start014InRegion1).
	self assert: 0 equals: (self arrivalsAt: #start014Elsewhere).
	self assert: { true. true } equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceRollbackTest >> testOuterVariableAssignedInASuccessfulTransactionIsKept [
	<conforms: 'R-17.2-01'>
	| var attempts |
	"§17.2's normative example, the success leg (ADR-019 C.3): attempts := 0, then attempts :=
	attempts + 1 inside Transaction atomic:; assuming no other writer, success leaves 1."
	attempts := 0.
	Transaction atomic: [ attempts := attempts + 1 ].
	self assert: 1 equals: attempts
]

{ #category : #tests }
ConformanceRollbackTest >> testOuterVariableAssignedInAnAbortedTransactionIsRestored [
	<conforms: 'R-17.2-01'>
	| var attempts seen |
	"§17.2's normative example, the abort leg (ADR-019 C.3, L.4): the same increment followed by an
	Error that crosses the boundary — the attempt saw 1, which the abort's message reports —, and
	a final abort leaves 0."
	attempts := 0.
	seen := [ Transaction atomic: [
			attempts := attempts + 1.
			Error signal: attempts printString ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: '1' equals: seen.
	self assert: 0 equals: attempts
]

{ #category : #tests }
ConformanceRollbackTest >> testEveryForcedRetryRestartsFromZero [
	<conforms: 'R-17.2-01'>
	<conforms: 'F-34.3-430'>
	| counter log script var task |
	"§17.2's normative example, the retry leg, order retryRestartsFromZero (§16.5, §17.2; ADR-019
	B.6, C.3, Q.5): a task runs attempts := 0. Transaction atomic: [ attempts := attempts + 1.
	sharedCounter increment ] with the counter in a SharedStorage cell, and the script forces
	two retries: the first attempt is held at #atomicBeforeCommit (its first arrival) while the
	test writes the counter, so its commit fails validation (D.5); the second is held at
	#counterRead172 (the role's second arrival), right after it read the counter, while the test
	writes it again, so its commit fails too; the third commits. Every attempt noted the value
	attempts reached — 1 each time: each internal retry starts from 0 —, success leaves 1, and
	the counter holds the test's last value plus one."
	counter := SharedStorage size: 1 initial: 0.
	log := self newLog.
	script := ScheduleScript named: #retryRestartsFromZero.
	script checkpoint: #atomicBeforeCommit for: 'attempt172' occurrence: 1.
	script checkpoint: #counterRead172 for: 'attempt172' occurrence: 2.
	script checkpoint: #firstConflictWritten172.
	script checkpoint: #secondConflictWritten172.
	script order: #firstConflictWritten172 before: #atomicBeforeCommit.
	script order: #secondConflictWritten172 before: #counterRead172.
	script checkpoint: #atomicEntered for: 'attempt172' occurrence: 3.
	self runSchedule: script during: [
		task := Task execute: [ ConformanceRollbackTest incrementOuterAndShared: counter log: log ].
		Checkpoint await: #atomicBeforeCommit.
		counter at: 1 put: 10.
		Checkpoint reach: #firstConflictWritten172.
		"A held arrival is passed, and traced, only once released: the second attempt is the one
		parked at a checkpoint after the first retry."
		self waitForArrivals: 1 at: #atomicRetrying.
		self waitUntil: [ self isProcessNamed: 'attempt172' waitingOn: #checkpoint ].
		counter at: 1 put: 20.
		Checkpoint reach: #secondConflictWritten172.
		self assert: #committed equals: task observation value ].
	self assert: 3 equals: (self arrivalsAt: #attempts172One).
	self assert: 0 equals: (self arrivalsAt: #attempts172More).
	self assert: 2 equals: (self arrivalsAt: #atomicRetrying).
	self assert: { 1 } equals: (self entriesOf: log).
	self assert: 21 equals: (counter at: 1)
]

{ #category : #tests }
ConformanceRollbackTest >> testTheNameThatAProcessGivesItselfOutlivesTheAbort [
	<conforms: 'F-34.3-906'>
	"§4.9: 'The change takes effect at once, is no part of the transactional state, and stays when the attempt is
	discarded.' The test, another process, reads the name while the transaction is held at #named906. It holds the
	name when the transaction has ended and a collection has run, and the process has it still. Up to 0.11 it had its
	old name again."
	| cells script var read var after |
	cells := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #nameReadBeforeTheAbort.
	script checkpoint: #named906.
	script checkpoint: #read906.
	script order: #read906 before: #named906.
	self runSchedule: script during: [ | process |
		process := [
			Processor activeProcess name: 'before'.
			cells at: 1 put: Processor activeProcess.
			[ Transaction atomic: [
				Processor activeProcess name: 'ab' , 3 printString.
				Checkpoint reach: #named906.
				Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ].
			Processor activeProcess name ] future.
		Checkpoint await: #named906.
		read := (cells at: 1) name.
		Checkpoint reach: #read906.
		after := process value ].
	RuntimeDiagnostics collectGarbage.
	self assert: 'ab3' equals: read.
	self assert: 'ab3' equals: after.
	self assert: 'ab3' equals: (cells at: 1) name
]
