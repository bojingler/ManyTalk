"The callback-identity rows of Companion §6 (Companion §2.1, §2.3–2.6; Foundation §2.5, §19.4,
§19.9; ADR-020 B.5, E.1, E.3, F.2, R.1): a callback's Process identity preserved across its
member's re-execution and discarded across its parent's retry (C-6-005, orders
identityAcrossChildRetry and identityAcrossParentRetry), and the failure export of a callback
Process across the child's abort and the parent's (C-6-006). A member records its identity as a
note — its Process's identity hash and its pid, read from RuntimeDiagnostics processes, since a
Process answers no pid of its own — which survives every discard; the transactions run in tasks
named after their roles, so that the test can write while a member or the parent is held.

Written by WS-D6's round 1; C-6-005's tests skip until WS-F4.1 (members, re-execution with the
same Process, the members' Process objects allocated in the parent attempt at admission) has
merged, C-6-006's until WS-X2.1 too (a member's export with the abort-boundary recipient of its
own label)."
Class {
	#name : #ConformanceCallbackIdentityTest,
	#superclass : #ConformanceClosedChildCase,
	#category : 'Conformance-ClosedChildren'
}

{ #category : #callbacks }
ConformanceCallbackIdentityTest class >> noteIdentityAt: anInteger reading: aCell tag: aString [
	"C-6-005's callback: name the process for its position, note 'id<aString> C<n> <hash> <pid>',
	and, for C0, read aCell and arrive at #c0Read<aString>, where a script may hold it."
	| process |
	ConformanceClosedChildCase memberAt: anInteger.
	process := Processor activeProcess.
	ConformanceClosedChildCase note: 'id' , aString , ' C' , anInteger printString , ' ' , process identityHash printString , ' '
		, (ConformanceClosedChildCase pidOfProcessNamed: 'C' , anInteger printString) printString.
	anInteger = 0 ifTrue: [
		aCell at: 1.
		Checkpoint reach: ('c0Read' , aString) asSymbol ].
	^ anInteger
]

{ #category : #tasks }
ConformanceCallbackIdentityTest class >> identitiesIn: aRole reading: aCell conflict: aConflict writing: anOut tag: aString log: aLog [
	"C-6-005's task: inside Transaction atomic:, which reads aConflict and writes anOut — a writing
	commit, validated —, two callbacks note their identities. The task logs the answers."
	| outcome |
	ConformanceClosedChildCase named: aRole.
	outcome := Transaction atomic: [
		ConformanceClosedChildCase note: 'attempt' , aString.
		aConflict at: 1.
		anOut at: 1 put: #written.
		(#(0 1) parallelCollect: [ :i | ConformanceCallbackIdentityTest noteIdentityAt: i reading: aCell tag: aString ]) size ].
	ConformanceClosedChildCase logEntry: outcome in: aLog.
	^ #done
]

{ #category : #callbacks }
ConformanceCallbackIdentityTest class >> failWithOwnProcess [
	"C-6-006's callback: note its Process's identity hash and fail with that Process as the
	#survivingReference of a ConformanceChildFailure."
	ConformanceClosedChildCase note: 'own006 ' , Processor activeProcess identityHash printString.
	(ConformanceChildFailure payload: 6 reference: Processor activeProcess) signal: 'the member fails with its own process'
]

{ #category : #tests }
ConformanceCallbackIdentityTest >> testIdentitySurvivesAChildReexecution [
	<conforms: 'C-6-005'>
	| cell conflict out log script ids |
	"Companion §6 'callback identity preserved across child retry but discarded across parent
	retry', order identityAcrossChildRetry (Companion §2.3: 'retry of that child preserves its
	logical Process identity'; §2.6: 'its identity hash and any assigned numeric ID survive
	unchanged'; ADR-020 B.5, E.1): C0 notes its Process's identity hash and pid, reads a shared cell
	and is held at #c0Read005a while the test writes the cell; released, its establishment finds the
	read stale and the owner re-executes it (#childInvalidated) with the same Process: the
	re-executed callback notes the same hash and pid."
	self skip: 'needs WS-F4.1 (ADR-020 S)'.
	cell := self newCell: 0.
	conflict := self newCell: 0.
	out := self newCell: nil.
	log := self newLog.
	script := ScheduleScript named: #identityAcrossChildRetry.
	script checkpoint: #c0Read005a for: 'C0' occurrence: 1.
	script checkpoint: #cellWritten005.
	script order: #cellWritten005 before: #c0Read005a.
	script checkpoint: #childInvalidated for: 'parent005a' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [
			ConformanceCallbackIdentityTest identitiesIn: 'parent005a' reading: cell conflict: conflict writing: out tag: '005a' log: log ].
		Checkpoint await: #c0Read005a.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWritten005.
		self assert: #done equals: task observation value ].
	ids := self notesBeginningWith: 'id005a C0 '.
	self assert: 2 equals: ids size.
	self assert: (ids at: 1) == (ids at: 2).
	self deny: ((ids at: 1) endsWith: ' nil').
	self assert: 1 equals: (self notesBeginningWith: 'id005a C1 ') size.
	self assert: { 2 } equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceCallbackIdentityTest >> testIdentityIsNewAfterAParentRetry [
	<conforms: 'C-6-005'>
	| cell conflict out log script first second |
	"Companion §6 'callback identity ... discarded across parent retry', order
	identityAcrossParentRetry (Companion §2.3: 'A new execution of the structured operation after
	parent rollback establishes new callback identities. The runtime must not reuse discarded
	identities'; §2.6; ADR-020 B.5, E.3): the parent's commit is held at #atomicBeforeCommit while
	the test writes a cell it read, so the transaction retries. The retried operation's members note
	other identities than the discarded ones: no (hash, pid) pair of the first attempt recurs, and
	no pid — never reused — either."
	self skip: 'needs WS-F4.1 (ADR-020 S)'.
	cell := self newCell: 0.
	conflict := self newCell: 0.
	out := self newCell: nil.
	log := self newLog.
	script := ScheduleScript named: #identityAcrossParentRetry.
	script checkpoint: #atomicBeforeCommit for: 'parent005b' occurrence: 1.
	script checkpoint: #conflictWritten005.
	script order: #conflictWritten005 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent005b' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [
			ConformanceCallbackIdentityTest identitiesIn: 'parent005b' reading: cell conflict: conflict writing: out tag: '005b' log: log ].
		Checkpoint await: #atomicBeforeCommit.
		conflict at: 1 put: 1.
		Checkpoint reach: #conflictWritten005.
		self assert: #done equals: task observation value ].
	self assert: 2 equals: (self arrivalsAt: #attempt005b).
	first := (self notesBeginningWith: 'id005b ') copyFrom: 1 to: 2.
	second := (self notesBeginningWith: 'id005b ') copyFrom: 3 to: 4.
	self assert: 4 equals: (self notesBeginningWith: 'id005b ') size.
	self deny: (first anySatisfy: [ :each | second includes: each ]).
	self deny: ((first collect: [ :each | (each substrings: ' ') last ]) anySatisfy: [ :pid |
		(second collect: [ :each | (each substrings: ' ') last ]) includes: pid ]).
	self assert: { 2 } equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceCallbackIdentityTest >> testACallbackProcessCrossesTheChildAbortButNotTheParents [
	<conforms: 'C-6-006'>
	| failure owns helds |
	"Companion §6 'failure export of a callback Process across child versus parent abort'
	(Companion §2.5: 'a callback Process may qualify as a surviving reference across that
	callback's child abort because its semantic allocation belongs to the parent attempt; it does
	not qualify as a surviving reference across rollback of the parent attempt that allocated it';
	§19.4, §19.9; ADR-020 B.5, F.2): a member fails with its own Process as the #survivingReference
	of a ConformanceChildFailure. Across the member's abort the aggregate's description holds that
	very Process — the parent notes its identity hash, the member's —; the outer transaction then
	aborts with a ConformanceChildFailure carrying it, and the outer boundary refuses it, discarded
	with the parent attempt: the delivery is a descriptive TransactionFailure, the field omitted."
	self skip: 'needs WS-F4.1, WS-X2.1 (ADR-020 S)'.
	failure := [ Transaction atomic: [
			| held |
			held := [ #(0) parallelCollect: [ :i | ConformanceCallbackIdentityTest failWithOwnProcess ].
				  nil ]
				on: CollectionFailure
				do: [ :aggregate | aggregate return: ((aggregate failures at: 1) fieldAt: #reference ifAbsent: [ nil ]) ].
			ConformanceClosedChildCase note: 'held006 ' , held identityHash printString.
			ConformanceClosedChildCase note: 'heldIsProcess006 ' , (held isKindOf: Process) printString.
			(ConformanceChildFailure payload: 6 reference: held) signal: 'the parent fails with it' ] ]
		on: TransactionFailure, ConformanceChildFailure
		do: [ :e | e return: e ].
	owns := self notesBeginningWith: 'own006 '.
	helds := self notesBeginningWith: 'held006 '.
	self assert: 1 equals: owns size.
	self assert: 1 equals: helds size.
	self assert: (owns first copyFrom: 8 to: owns first size) = (helds first copyFrom: 9 to: helds first size).
	self assert: 1 equals: (self arrivalsAt: #'heldIsProcess006 true').
	self assert: (failure isKindOf: TransactionFailure).
	self assert: failure isDescriptive.
	self assert: #ConformanceChildFailure equals: failure tag.
	self assert: failure description isOmitted
]
