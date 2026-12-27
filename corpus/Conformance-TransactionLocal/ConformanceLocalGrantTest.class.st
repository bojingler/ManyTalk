"The transaction-local-grant rows of §34.3 re-staged to stage 6 (D32; spec §4.11.6, §4.14.2,
§4.15.6, §4.16.5–4.16.7, §16.1, §20.13; ADR-020 H.2, H.5, H.7, I.1–I.8, R.1): an ordinary write
delayed without OwnershipError by a member's read-only transaction-local grant (F-34.3-080, order
readOnlyBorrowDelaysWrite), across a retry (F-34.3-081, order delayedWriteAcrossRetry), an abort
(F-34.3-082, order delayedWriteAcrossAbort) and until the member's delegates settle (F-34.3-083,
order writeAfterDescendantsSettle); an external borrow establishment coordinating (F-34.3-084,
order externalBorrowCoordinates; both its constructions refused for their independent reason, the
owner's decision of 2026-10-22, ADR-020 R.2); the independent reasons still refusing — an ordinary grant
beside a transaction-local one (F-34.3-085), a read-only reference (F-34.3-086); a waiting write
cancelled unperformed (F-34.3-087, order cancelSuspendedWrite); revalidation after the wait
meeting an independent change (F-34.3-088, order revalidationAfterSuspension); no starvation under
a loop of transactions (F-34.3-089); and grants observable only as diagnostics (F-34.3-091). An
allocation into a shared region that a transaction lends to a member waits as a write does (§4.12.2,
order allocationAwaitsLocalGrant; no row of its own). The test process is the transaction's parent and the storage's manager; the writer and the drivers
are tasks (ConformanceTransactionLocalCase).

Written by WS-D6's round 1; run since WS-A10.2 (the plans' grants inside attempts, ADR-020 H.2,
I.6, I.8) joined WS-F4.1's transaction-compatible collections."
Class {
	#name : #ConformanceLocalGrantTest,
	#superclass : #ConformanceTransactionLocalCase,
	#category : 'Conformance-TransactionLocal'
}

{ #category : #callbacks }
ConformanceLocalGrantTest class >> memberFailingAfterReading: aReference tag: aString [
	"F-34.3-082's member: as member:reading:trigger:tag:, then it fails, so the transaction's
	operation fails and, unhandled, aborts the transaction."
	ConformanceTransactionLocalCase member: 'member' , aString reading: aReference trigger: nil tag: aString.
	Error signal: 'the member fails while the writer waits'
]

{ #category : #callbacks }
ConformanceLocalGrantTest class >> delegatingMember: aFootprint reading: aReference tag: aString [
	"F-34.3-083's member, holding its own exclusive transaction-local lease of the storage with
	read-only delegation (assignment #each: the footprint for this one invocation, so that the
	lease is the member's and not the operation's, ADR-018 B.7): it lends the footprint read-only
	to two nested members of its own (ADR-020 H.6), each waiting for the writer's park and reading
	the cell, and answers their answers' count once they have settled."
	ConformanceTransactionLocalCase named: 'member' , aString.
	ConformanceTransactionLocalCase note: 'memberHolds' , aString.
	^ (#(1 2)
		parallelCollect: [ :j |
			| parked value |
			ConformanceTransactionLocalCase named: 'nested' , aString.
			parked := ConformanceTransactionLocalCase awaitAccessWaitOf: 'writer' , aString orNote: ('writerWrote' , aString) asSymbol.
			value := aReference at: 1.
			ConformanceTransactionLocalCase note: 'nestedSaw' , aString , ' ' , parked printString , ' ' , value printString.
			value ]
		under: (BorrowRequest readOnly: aFootprint)) size
]

{ #category : #tasks }
ConformanceLocalGrantTest class >> allocateInto: aDescriptor tag: aString log: aLog [
	"F-34.3-084's first construction (WS-D6.1's), in a task — role 'parent<aString>' — that holds
	the shared region but does not manage it: inside its transaction one member would hold an
	allocation lease into the region (AllocationRequest into:named: of the region's descriptor),
	allocate a node under it and note #memberAllocated<aString>. The plan is refused at the
	operation's admission, before any member starts: a shared region is no eligible destination
	(§4.21.2) — OwnershipError, at once and before effect. The transaction handles the refusal,
	notes #refused<aString>, waits for the manager's borrow (#managerLent<aString>) and commits,
	unaffected. The task logs the refusal's class name, whether its reason is §4.21.2's, and the
	transaction's answer."
	| outcome |
	ConformanceTransactionLocalCase named: 'parent' , aString.
	outcome := Transaction atomic: [
		| refusal |
		refusal := [
			#(1)
				parallelDo: [ :i :authority |
					(authority allocationNamed: #growth) allocateDuring: [ Array new: 4 ].
					ConformanceTransactionLocalCase note: 'memberAllocated' , aString ]
				under: (AllocationRequest into: aDescriptor named: #growth).
			#(#none false) ]
				on: OwnershipError
				do: [ :e | e return: { e class name asSymbol. e messageText includesSubstring: '4.21.2' } ].
		ConformanceTransactionLocalCase note: 'refused' , aString.
		Checkpoint await: ('managerLent' , aString) asSymbol.
		refusal , #(#committed) ].
	outcome do: [ :each | ConformanceTransactionLocalCase logEntry: each in: aLog ].
	^ outcome last
]

{ #category : #tasks }
ConformanceLocalGrantTest class >> borrowFootprint: aFootprint holding: aReference tag: aString log: aLog [
	"F-34.3-084's second construction (R.1's), in a task — role 'outside<aString>' — outside any
	transaction. It lawfully holds aReference, a read-write SharedReference to the storage, whose
	manager is the test process — the transaction's process —, and aFootprint, the storage's
	footprint (a description, which grants nothing, §4.11.2). Once a member holds its
	transaction-local exclusive grant of the storage (#memberHolds<aString>) the task asks for an
	ordinary TaskScope fork under BorrowRequest exclusive: aFootprint. The establishment is refused
	at the fork: send, at once, before any effect and without waiting: only the owner of a
	footprint, a lease holder or a shared storage's manager may issue a borrow (§4.15.2), so the
	outside execution may not issue this one, whatever the transaction-local grant. The task logs
	the refusal's class name, whether its reason is the issuer's authority, and whether it names a
	transaction-local grant, then notes #outsideRefused<aString>; it answers whether it held no
	reference."
	| answer |
	ConformanceTransactionLocalCase named: 'outside' , aString.
	ConformanceTransactionLocalCase awaitNote: ('memberHolds' , aString) asSymbol.
	answer := TaskScope run: [ :scope |
		[ scope
				fork: [ ConformanceTransactionLocalCase note: 'outsideForkRan' , aString ]
				under: (BorrowRequest exclusive: aFootprint).
		  #(#none false false) ]
			on: OwnershipError, BorrowConflict
			do: [ :e | e return: { e class name asSymbol. e messageText includesSubstring: 'can lend it'. e messageText includesSubstring: 'transaction-local' } ] ].
	answer do: [ :each | ConformanceTransactionLocalCase logEntry: each in: aLog ].
	ConformanceTransactionLocalCase note: 'outsideRefused' , aString.
	^ aReference isNil
]

{ #category : #tasks }
ConformanceLocalGrantTest class >> lendOnward: aFootprint tag: aString [
	"F-34.3-085's fork, holding an ordinary read-only lease of the storage with read-only
	delegation: inside Transaction atomic: it lends the footprint read-only to one member — a
	transaction-local grant beside its own ordinary one —, which notes #memberHolds<aString> and
	waits until the manager has checked (#managerChecked<aString>)."
	ConformanceTransactionLocalCase named: 'holder' , aString.
	^ Transaction atomic: [
		#(1)
			parallelDo: [ :i |
				ConformanceTransactionLocalCase named: 'member' , aString.
				ConformanceTransactionLocalCase note: 'memberHolds' , aString.
				Checkpoint await: ('managerChecked' , aString) asSymbol ]
			under: (BorrowRequest readOnly: aFootprint).
		#committed ]
]

{ #category : #tasks }
ConformanceLocalGrantTest class >> writeOnceInto: aReference rounds: aRounds log: aLog [
	"F-34.3-089's writer: once a member of the loop runs, read the loop's round, write cell 1 of
	aReference with at:put: — delayed by the members' transaction-local read-only grant —, read
	the round again and log both."
	| start end |
	ConformanceTransactionLocalCase named: 'writer089'.
	Checkpoint await: #memberRunning089.
	start := aRounds at: 1.
	aReference at: 1 put: #written.
	end := aRounds at: 1.
	ConformanceTransactionLocalCase logEntry: start in: aLog.
	ConformanceTransactionLocalCase logEntry: end in: aLog.
	^ end - start
]

{ #category : #callbacks }
ConformanceLocalGrantTest class >> lingerReading: aReference [
	"F-34.3-089's member: note that it runs, yield a while — the grant held — and read the cell."
	ConformanceTransactionLocalCase note: #memberRunning089.
	1 to: 20 do: [ :k | Processor yield ].
	^ aReference at: 1
]

{ #category : #tasks }
ConformanceLocalGrantTest class >> subLend: aFootprint tag: aString [
	"F-34.3-091's fork, holding an ordinary exclusive lease of the whole shared region with
	read-only delegation, its footprint aFootprint (the lease's own, BorrowLease >> footprint):
	inside Transaction atomic: it lends aFootprint read-only to one member — a transaction-local
	grant —, which notes its pid and #memberHolds<aString> and waits until the manager has
	inspected (#managerInspected<aString>)."
	ConformanceTransactionLocalCase named: 'holder' , aString.
	ConformanceTransactionLocalCase note: 'holderPid' , aString , ' ' , (ConformanceTransactionLocalCase pidOfProcessNamed: 'holder' , aString) printString.
	^ Transaction atomic: [
		#(1)
			parallelDo: [ :i |
				ConformanceTransactionLocalCase named: 'member' , aString.
				ConformanceTransactionLocalCase note: 'memberHolds' , aString.
				Checkpoint await: ('managerInspected' , aString) asSymbol ]
			under: (BorrowRequest readOnly: aFootprint).
		#committed ]
]

{ #category : #tests }
ConformanceLocalGrantTest >> testAReadOnlyLocalGrantDelaysAnOrdinaryWrite [
	<conforms: 'F-34.3-080'>
	| control storage plan log script var answers |
	"§34.3 'a transaction-local read-only borrow delaying an ordinary shared write without
	producing OwnershipError', order readOnlyBorrowDelaysWrite (§4.16.6 'Required external
	behavior', §4.15.6, §4.11.6; ADR-020 I.1, I.4, I.6): inside the manager's transaction a member
	holds a read-only transaction-local grant of a SharedStorage. An ordinary writer's at:put: waits
	— parked on #access — without OwnershipError; while it waits the member still reads the value
	from before the write; the write lands after the member's establishment and the operation's
	end returned the grant (#childEstablished, #leaseReturned, then the writer's performing
	#awaitBeforeAccess: the transparent wait's arrival before its write, ADR-019 P). The member
	cannot return the grant earlier (§4.16.1; F-34.3-239)."
	ConformanceTransactionLocalCase named: 'manager080'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	plan := BorrowRequest readOnly: control footprint.
	log := self newLog.
	script := ScheduleScript named: #readOnlyBorrowDelaysWrite.
	script checkpoint: #memberHolds080 for: 'member080' occurrence: 1.
	script checkpoint: #writerBegins080 for: 'writer080'.
	script order: #memberHolds080 before: #writerBegins080.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ ConformanceTransactionLocalCase write: #after into: storage tag: '080' log: log ].
		answers := Transaction atomic: [
			#(1) parallelCollect: [ :i | ConformanceTransactionLocalCase member: 'member080' reading: storage trigger: nil tag: '080' ] under: plan ].
		self assert: #ok equals: writer observation value ].
	self assert: #(#before) asArray equals: answers.
	self assert: #after equals: (storage at: 1).
	self assert: { #ok } equals: (self entriesOf: log).
	self assert: 1 equals: (self arrivalsAt: #'writerParked080 true').
	self assertPassOf: #childEstablished occurrence: 1 before: #writerWrote080 occurrence: 1.
	self assertPassOf: #leaseReturned occurrence: 1 before: #writerWrote080 occurrence: 1.
	self assert: (self indexOf: #leaseReturned occurrence: 1)
		< (self lastIndexOf: #awaitBeforeAccess before: (self indexOf: #writerWrote080 occurrence: 1))
]

{ #category : #tests }
ConformanceLocalGrantTest >> testADelayedWriteLandsAcrossARetry [
	<conforms: 'F-34.3-081'>
	| control storage trigger plan log script var answers performing |
	"§34.3 'the same scenario followed by transaction retry', order delayedWriteAcrossRetry
	(§4.16.5 'parent retry first stops affected children and returns their grants', §4.16.6
	'Preservation of the grant'; ADR-020 E.3, I.5, I.6; R.5's trigger): while the writer waits, the
	driver writes the trigger the parent read and the member, released, reads it: the transaction
	is doomed (#familyDoomed, detected by the member). The member is stopped and the grant returned
	(#leaseReturned) before the write lands; the write — its performing #awaitBeforeAccess, right
	before it — lands before the retried operation's grant (its #collectionAdmitted): the writer's
	registration in the storage's pending count holds the retried admission back until the
	writer's re-executed access has its verdict (ADR-020 I.5), so the retried member reads the
	written value. The writer met no OwnershipError."
	ConformanceTransactionLocalCase named: 'manager081'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	trigger := self newCell: 0.
	plan := BorrowRequest readOnly: control footprint.
	log := self newLog.
	script := ScheduleScript named: #delayedWriteAcrossRetry.
	script checkpoint: #memberHolds081 for: 'member081' occurrence: 1.
	script checkpoint: #writerBegins081 for: 'writer081'.
	script order: #memberHolds081 before: #writerBegins081.
	script checkpoint: #memberRead081 for: 'member081' occurrence: 1.
	script checkpoint: #triggerWritten081.
	script order: #triggerWritten081 before: #memberRead081.
	script checkpoint: #familyDoomed for: 'member081' occurrence: 1.
	script checkpoint: #collectionAdmitted for: 'manager081' occurrence: 2.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ ConformanceTransactionLocalCase write: #after into: storage tag: '081' log: log ].
		Task execute: [ ConformanceTransactionLocalCase writeTrigger: trigger after: #memberRead081 tag: '081' ].
		answers := Transaction atomic: [
			trigger at: 1.
			#(1) parallelCollect: [ :i | ConformanceTransactionLocalCase member: 'member081' reading: storage trigger: trigger tag: '081' ] under: plan ].
		self assert: #ok equals: writer observation value ].
	self assert: #(#after) asArray equals: answers.
	self assert: #after equals: (storage at: 1).
	self assert: { #ok } equals: (self entriesOf: log).
	self assert: #(#'memberSaw081 #before' #'memberSaw081 #after') asArray equals: (self notesBeginningWith: 'memberSaw081 ').
	self assertPassOf: #familyDoomed occurrence: 1 before: #leaseReturned occurrence: 1.
	self assertPassOf: #leaseReturned occurrence: 1 before: #writerWrote081 occurrence: 1.
	performing := self lastIndexOf: #awaitBeforeAccess before: (self indexOf: #writerWrote081 occurrence: 1).
	self assert: (performing > 0 and: [ performing < (self indexOf: #collectionAdmitted occurrence: 2) ])
]

{ #category : #tests }
ConformanceLocalGrantTest >> testADelayedWriteLandsAfterAnAbort [
	<conforms: 'F-34.3-082'>
	| control storage plan log script var outcome |
	"§34.3 'the same scenario followed by final transaction abort', order delayedWriteAcrossAbort
	(§4.16.5 'child failure or cancellation returns its grants after discarding its
	contribution', §4.11.6 'rollback cannot restore authority until affected executions have
	settled'; ADR-020 I.6): while the writer waits, the member fails; the failure, unhandled,
	aborts the transaction (#atomicRolledBack). The member is settled — its failure established,
	its grant returned — before the write lands, and the writer met no OwnershipError."
	ConformanceTransactionLocalCase named: 'manager082'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	plan := BorrowRequest readOnly: control footprint.
	log := self newLog.
	script := ScheduleScript named: #delayedWriteAcrossAbort.
	script checkpoint: #memberHolds082 for: 'member082' occurrence: 1.
	script checkpoint: #writerBegins082 for: 'writer082'.
	script order: #memberHolds082 before: #writerBegins082.
	script checkpoint: #atomicRolledBack for: 'manager082' occurrence: 1.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ ConformanceTransactionLocalCase write: #after into: storage tag: '082' log: log ].
		outcome := [ Transaction atomic: [
				#(1) parallelDo: [ :i | ConformanceLocalGrantTest memberFailingAfterReading: storage tag: '082' ] under: plan.
				#committed ] ]
			on: CollectionFailure, TransactionFailure
			do: [ :e | e return: #aborted ].
		self assert: #ok equals: writer observation value ].
	self assert: #aborted equals: outcome.
	self assert: #after equals: (storage at: 1).
	self assert: { #ok } equals: (self entriesOf: log).
	self assert: 1 equals: (self arrivalsAt: #'writerParked082 true').
	self assertPassOf: #childEstablished occurrence: 1 before: #writerWrote082 occurrence: 1.
	self assertPassOf: #leaseReturned occurrence: 1 before: #writerWrote082 occurrence: 1
]

{ #category : #tests }
ConformanceLocalGrantTest >> testAWriteWaitsForTheDelegatesToSettle [
	<conforms: 'F-34.3-083'>
	| control storage footprint log script var answer wrote performing |
	"§34.3 'a delayed write proceeding only after borrowers and authorized descendants can no
	longer access the returned grant', order writeAfterDescendantsSettle (§4.16.1 'Settles
	authorized descendants still using delegated authority', §4.16.6; ADR-020 H.6, I.6): the member
	holds an exclusive transaction-local grant with read-only delegation and lends the footprint
	to two nested members of its own. The writer begins once the member's nested operation is
	admitted (#collectionAdmitted in the member's name), so that the delegated read-only grants are
	live before it waits: a transaction-local establishment over a footprint an ordinary waiter
	waits for would be an internal conflict that dooms the member's transaction (ADR-020 I.5). The
	writer waits; both nested members read the value from before the write while it waits. The write proceeds only after the nested members and the member
	have settled: the nested members' two #childEstablished, the member's completion (the third
	#childCompleted) and the return of its grant (#leaseReturned, which its owner passes as it
	returns it at the member's establishment, ADR-020 I.6) come before the writer's performing
	#awaitBeforeAccess, and the member's #childEstablished — the owner's arrival after that
	return, the step's last effect (P), which the woken writer may overtake under the parallel
	executor — follows. The member cannot return its lease earlier (§4.16.1; F-34.3-239)."
	ConformanceTransactionLocalCase named: 'manager083'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	footprint := control footprint.
	log := self newLog.
	script := ScheduleScript named: #writeAfterDescendantsSettle.
	script checkpoint: #collectionAdmitted for: 'member083' occurrence: 1.
	script checkpoint: #writerBegins083 for: 'writer083'.
	script order: #collectionAdmitted before: #writerBegins083.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ ConformanceTransactionLocalCase write: #after into: storage tag: '083' log: log ].
		answer := Transaction atomic: [
			(#(1)
				parallelCollect: [ :i | ConformanceLocalGrantTest delegatingMember: footprint reading: storage tag: '083' ]
				under: (BorrowRequest mode: #exclusive footprint: { footprint } delegation: #readOnly assignment: #each)) first ].
		self assert: #ok equals: writer observation value ].
	self assert: 2 equals: answer.
	self assert: #after equals: (storage at: 1).
	self assert: #(#'nestedSaw083 true #before' #'nestedSaw083 true #before') asArray equals: (self notesBeginningWith: 'nestedSaw083 ').
	wrote := self indexOf: #writerWrote083 occurrence: 1.
	performing := self lastIndexOf: #awaitBeforeAccess before: wrote.
	self assert: 3 equals: (self arrivalsAt: #childEstablished).
	self assert: (self indexOf: #childEstablished occurrence: 2) < performing.
	self assert: (self indexOf: #childCompleted occurrence: 3) < performing.
	self assert: (self lastIndexOf: #leaseReturned before: performing) > (self indexOf: #childCompleted occurrence: 3)
]

{ #category : #tests }
ConformanceLocalGrantTest >> testAnExternalBorrowCoordinates [
	<conforms: 'F-34.3-084'>
	| shared descriptor log script var fault control storage footprint outsideLog outside answers |
	"§34.3 'an external borrow-establishment operation coordinating rather than receiving
	BorrowConflict solely because of a transaction-local grant', order externalBorrowCoordinates
	(§4.16.6 'Covered operations: establishment of another borrow'; ADR-020 R.2). Neither of the
	row's constructions is authorized, so the owner decided (2026-10-22): 'resume with F-34.3-084
	and 105 unchanged, but conduct on the assertation that they must result in an error'. Each
	construction is kept and results in the refusal the specification gives at the first step it
	does not authorize — signalled at once and before effect, never a wait or a coordination, the
	transaction and its members unaffected —, for its independent reason, not the
	transaction-local grant.

	WS-D6.1's construction: inside the transaction of a task that holds a shared region but does
	not manage it, a member's AllocationRequest into: the region. A shared region is no eligible
	destination (§4.21.2: 'Shared regions, transfer escrow, and runtime-protected regions are not
	eligible under this protocol'): the admission is refused with OwnershipError naming §4.21.2,
	no member starts, nothing is allocated, the transaction handles it and commits; and nothing
	then excludes the manager's read-only whole-region borrow for a fork of its own, accepted at
	once while the task's transaction is still open.

	R.1's construction: while a member of the test process's transaction holds an exclusive
	transaction-local grant of a SharedStorage the test process manages, an ordinary task outside
	the transaction — holding a read-write SharedReference to the storage and its footprint —
	asks for a TaskScope fork under BorrowRequest exclusive: of that footprint. The outside
	execution may not issue that borrow (§4.15.2: only an owner, a lease holder or a shared
	storage's manager may): OwnershipError at once, its reason the issuer's authority, no
	transaction-local grant named, the fork never runs; the member, which waited for the refusal,
	reads the storage, and the transaction commits."
	ConformanceTransactionLocalCase named: 'manager084'.
	shared := SharedRegion create.
	descriptor := shared descriptor.
	log := self newLog.
	script := ScheduleScript named: #externalBorrowCoordinates.
	script checkpoint: #refused084 for: 'parent084'.
	script checkpoint: #managerLends084 for: 'manager084'.
	script order: #refused084 before: #managerLends084.
	self runSchedule: script during: [
		| holder |
		holder := Task execute: [ ConformanceLocalGrantTest allocateInto: descriptor tag: '084' log: log ].
		Checkpoint reach: #managerLends084.
		fault := ConformanceTransactionLocalCase faultOf: [
			TaskScope run: [ :scope |
				scope
					fork: [ ConformanceTransactionLocalCase note: #forkRan084 ]
					under: (BorrowRequest readOnly: shared control wholeRegionFootprint).
				scope join ] ].
		ConformanceTransactionLocalCase note: #managerLent084.
		self assert: #committed equals: holder observation value ].
	self assert: #ok equals: fault.
	self assert: #(#OwnershipError true #committed) asArray equals: (self entriesOf: log).
	self assert: 0 equals: (self arrivalsAt: #memberAllocated084).
	self assertPassOf: #refused084 occurrence: 1 before: #forkRan084 occurrence: 1.
	self assertPassOf: #forkRan084 occurrence: 1 before: #managerLent084 occurrence: 1.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	footprint := control footprint.
	outsideLog := self newLog.
	outside := Task execute: [ ConformanceLocalGrantTest borrowFootprint: footprint holding: storage tag: '084b' log: outsideLog ].
	answers := Transaction atomic: [
		#(1) parallelCollect: [ :i |
				ConformanceTransactionLocalCase named: 'member084b'.
				ConformanceTransactionLocalCase note: #memberHolds084b.
				ConformanceTransactionLocalCase awaitNote: #outsideRefused084b.
				storage at: 1 ]
			under: (BorrowRequest exclusiveEach: { footprint }) ].
	self assert: false equals: outside observation value.
	self assert: #(#before) asArray equals: answers.
	self assert: #(#OwnershipError true false) asArray equals: (self entriesOf: outsideLog).
	self assert: 0 equals: (self arrivalsAt: #outsideForkRan084b)
]

{ #category : #tests }
ConformanceLocalGrantTest >> testAnIndependentOrdinaryGrantStillRefuses [
	<conforms: 'F-34.3-085'>
	| control storage footprint var faults |
	"§34.3 'an independent ordinary grant still producing the specified authority or borrow-conflict
	error' (§4.16.6: 'It does not require an operation to wait when an independent reason already
	requires rejection ... an ordinary incompatible lease still causes BorrowConflict'; §4.15.6;
	ADR-020 I.1, I.4; ADR-019 I.1): the manager lends its storage read-only, with read-only
	delegation, to an ordinary fork, which runs a transaction whose member holds a transaction-local
	read-only grant of the same footprint beside the fork's ordinary one. While the member holds
	it, the manager's ordinary write is AccessSuspended at once and its conflicting ordinary borrow
	— an exclusive one, for another fork, whose refusal is signalled at the fork: send in its
	scope's body, which answers it — BorrowConflict at once: the independent reasons win over
	coordination, nothing waits. An external verdict holds as recorded (D35, question 10)."
	ConformanceTransactionLocalCase named: 'manager085'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	footprint := control footprint.
	TaskScope run: [ :scope |
		scope
			fork: [ ConformanceLocalGrantTest lendOnward: footprint tag: '085' ]
			under: (BorrowRequest readOnly: footprint delegation: #readOnly).
		Checkpoint await: #memberHolds085.
		faults := {
			ConformanceTransactionLocalCase faultOf: [ storage at: 1 put: #manager ].
			TaskScope run: [ :inner |
				ConformanceTransactionLocalCase faultOf: [
					inner fork: [ #never ] under: (BorrowRequest exclusive: footprint) ] ] }.
		ConformanceTransactionLocalCase note: #managerChecked085.
		scope join ].
	self assert: { #AccessSuspended. #BorrowConflict } equals: faults.
	self assert: #before equals: (storage at: 1)
]

{ #category : #tests }
ConformanceLocalGrantTest >> testAReadOnlyReferenceStillCannotWrite [
	<conforms: 'F-34.3-086'>
	| control storage reader plan log writer answers |
	"§34.3 'a write through a read-only shared reference still failing despite concurrent
	transaction-local borrowing' (§4.16.6: 'a read-only shared reference still cannot write';
	§4.14.2, §4.14.3; ADR-020 I.1): while a member holds a transaction-local grant of the storage,
	a writer holding only a read-only SharedReference — started once the member holds — writes:
	OwnershipError at once — the member waits for the writer's note before it goes on, so nothing
	waited for the grant —, and the cell is unchanged."
	ConformanceTransactionLocalCase named: 'manager086'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	reader := storage readOnly.
	plan := BorrowRequest readOnly: control footprint.
	log := self newLog.
	writer := Task execute: [
		Checkpoint await: #memberHolds086.
		ConformanceTransactionLocalCase write: #reader into: reader tag: '086' log: log ].
	answers := Transaction atomic: [
		#(1) parallelCollect: [ :i |
				ConformanceTransactionLocalCase named: 'member086'.
				ConformanceTransactionLocalCase note: #memberHolds086.
				ConformanceTransactionLocalCase awaitNote: #writerWrote086.
				storage at: 1 ]
			under: plan ].
	self assert: #OwnershipError equals: writer observation value.
	self assert: #(#before) asArray equals: answers.
	self assert: #before equals: (storage at: 1).
	self assert: { #OwnershipError } equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceLocalGrantTest >> testACancelledWaitingWriteIsNotPerformed [
	<conforms: 'F-34.3-087'>
	| control storage plan log script var answers var outcome |
	"§34.3 'cancellation of an operation suspended by a transaction-local grant leaving that
	operation unperformed', order cancelSuspendedWrite (§4.16.6 'Waiting and cancellation':
	'cancellation accepted before the operation's acceptance or linearization leaves that operation
	unperformed; cancellation does not itself cancel the transaction holding the grant'; ADR-020
	I.4): while the member holds its grant the writer waits; a canceller holding the writer's
	CancellationCapability cancels it at its park. The writer ends cancelled without writing; the
	member, which waited for the cancellation, reads the value from before; the transaction commits
	unaffected and the cell never received the writer's value."
	ConformanceTransactionLocalCase named: 'manager087'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	plan := BorrowRequest readOnly: control footprint.
	log := self newLog.
	script := ScheduleScript named: #cancelSuspendedWrite.
	script checkpoint: #memberHolds087 for: 'member087' occurrence: 1.
	script checkpoint: #writerBegins087 for: 'writer087'.
	script order: #memberHolds087 before: #writerBegins087.
	self runSchedule: script during: [
		| writer capability |
		writer := Task execute: [ ConformanceTransactionLocalCase write: #cancelled into: storage tag: '087' log: log ].
		capability := writer cancellation.
		Task execute: [ ConformanceTransactionLocalCase cancel: capability whenWaiting: 'writer087' tag: '087' ].
		answers := Transaction atomic: [
			#(1) parallelCollect: [ :i |
					ConformanceTransactionLocalCase named: 'member087'.
					ConformanceTransactionLocalCase note: #memberHolds087.
					ConformanceTransactionLocalCase awaitNote: #writerCancelled087 orNote: #writerWrote087.
					storage at: 1 ]
				under: plan ].
		outcome := writer observation awaitOutcome ].
	self assert: outcome isCancelled.
	self assert: #(#before) asArray equals: answers.
	self assert: #before equals: (storage at: 1).
	self assert: #() asArray equals: (self entriesOf: log).
	self assert: 0 equals: (self arrivalsAt: #writerWrote087)
]

{ #category : #tests }
ConformanceLocalGrantTest >> testRevalidationFindsAnIndependentChange [
	<conforms: 'F-34.3-088'>
	| control storage footprint plan log script var answers |
	"§34.3 'revalidation detecting an independent authority change after transparent suspension',
	order revalidationAfterSuspension (§4.16.6 'Revalidation after suspension': 'No operation may
	use pre-suspension validation as a permanent authorization'; 'A delayed write does not become
	authorized merely because the exclusion ended'; ADR-020 I.4, I.5; ADR-019 F.3): the writer
	waits on the member's grant; once the grant has returned, the script holds the writer at its
	first #awaitBeforeAccess — the woken access, about to perform after it revalidated (the
	transparent wait's arrival, ADR-019 F.3, I.2, P), a hold leaving it unperformed. Meanwhile the
	manager, after its transaction and once the writer is held there, lends the storage
	exclusively to an ordinary fork. Released, the
	writer revalidates from its start and meets the fork's ordinary grant: AccessSuspended, the
	independent reason, and the cell keeps its value."
	ConformanceTransactionLocalCase named: 'manager088'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	footprint := control footprint.
	plan := BorrowRequest readOnly: footprint.
	log := self newLog.
	script := ScheduleScript named: #revalidationAfterSuspension.
	script checkpoint: #memberHolds088 for: 'member088' occurrence: 1.
	script checkpoint: #writerBegins088 for: 'writer088'.
	script order: #memberHolds088 before: #writerBegins088.
	script checkpoint: #awaitBeforeAccess for: 'writer088' occurrence: 1.
	script checkpoint: #exclusiveLent088.
	script order: #exclusiveLent088 before: #awaitBeforeAccess.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ ConformanceTransactionLocalCase write: #after into: storage tag: '088' log: log ].
		answers := Transaction atomic: [
			#(1) parallelCollect: [ :i | ConformanceTransactionLocalCase member: 'member088' reading: storage trigger: nil tag: '088' ] under: plan ].
		Checkpoint await: #awaitBeforeAccess.
		TaskScope run: [ :scope |
			scope
				fork: [
					ConformanceTransactionLocalCase note: #exclusiveLent088.
					[ (log at: 1) = 0 ] whileTrue: [ Processor yield ].
					#lent ]
				under: (BorrowRequest exclusive: footprint).
			scope join ].
		self assert: #AccessSuspended equals: writer observation value ].
	self assert: #(#before) asArray equals: answers.
	self assert: { #AccessSuspended } equals: (self entriesOf: log).
	self assert: #before equals: (storage at: 1)
]

{ #category : #children }
ConformanceLocalGrantTest class >> allocateAsWriterIn: aSharedRegion log: aLog [
	"An allocation into aSharedRegion by a process outside the transaction, noted as a write is."
	self named: 'writerGrowth'.
	Checkpoint reach: #writerBeginsGrowth.
	self
		logEntry: (self faultOf: [ aSharedRegion allocateDuring: [ Array new: 1 ] ])
		in: aLog.
	self note: 'writerWroteGrowth'
]

{ #category : #children }
ConformanceLocalGrantTest class >> memberHolding: aSharedRegion [
	"The holder of the whole region: whether the other process came to wait for the grant, and what
	an allocation of the member's own met."
	| parked |
	self named: 'memberGrowth'.
	self note: 'memberHoldsGrowth'.
	parked := self awaitAccessWaitOf: 'writerGrowth' orNote: #writerWroteGrowth.
	^ parked -> (self faultOf: [ aSharedRegion allocateDuring: [ Array new: 1 ] ])
]

{ #category : #tests }
ConformanceLocalGrantTest >> testAnAllocationWaitsForAnotherTransactionsGrant [
	"§4.12.2 'Allocation into a lent region', §4.16.6 (ADR-018's amendment for lent regions; ADR-020
	I.1, I.4): a transaction lends a whole shared region exclusively to a member. The grant is no
	ordinary one, so the allocation of a process outside the transaction meets no AccessSuspended:
	it waits, as an access does, and is made once the grant has returned. The holder allocates
	meanwhile."
	| shared plan log script var answers |
	ConformanceTransactionLocalCase named: 'managerGrowth'.
	shared := SharedRegion create.
	plan := BorrowRequest exclusive: shared control wholeRegionFootprint.
	log := self newLog.
	script := ScheduleScript named: #allocationAwaitsLocalGrant.
	script checkpoint: #memberHoldsGrowth for: 'memberGrowth' occurrence: 1.
	script checkpoint: #writerBeginsGrowth for: 'writerGrowth'.
	script order: #memberHoldsGrowth before: #writerBeginsGrowth.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ ConformanceLocalGrantTest allocateAsWriterIn: shared log: log ].
		answers := Transaction atomic: [
			#(1) parallelCollect: [ :i | ConformanceLocalGrantTest memberHolding: shared ] under: plan ].
		writer observation value ].
	self assert: true equals: (answers at: 1) key.
	self assert: #ok equals: (answers at: 1) value.
	self assert: #(#ok) asArray equals: (self entriesOf: log).
	self assertPassOf: #leaseReturned occurrence: 1 before: #writerWroteGrowth occurrence: 1
]

{ #category : #tests }
ConformanceLocalGrantTest >> testRepeatedLocalGrantsDoNotStarveAWriter [
	<conforms: 'F-34.3-089'>
	| control storage plan rounds log writer entries |
	"§34.3 'repeated transaction-local reacquisition not permanently starving an eligible external
	access' (§4.16.6 'Progress'; ADR-020 I.5, D35 question 5: the pending count an ordinary waiter
	registers, which a re-grant waits out): the manager runs a loop of ten transactions, each
	lending the storage read-only to two members that linger, against one ordinary writer that
	starts while a member runs. The writer performs within two of the loop's transactions — the
	round it read before its write and the one after differ by at most 2 —, under both executors:
	a bound by transactions, not by time (ADR-020 R.2)."
	ConformanceTransactionLocalCase named: 'manager089'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	plan := BorrowRequest readOnly: control footprint.
	rounds := self newCell: 0.
	log := self newLog.
	writer := Task execute: [ ConformanceLocalGrantTest writeOnceInto: storage rounds: rounds log: log ].
	1 to: 10 do: [ :round |
		rounds at: 1 put: round.
		Transaction atomic: [ #(1 2) parallelDo: [ :i | ConformanceLocalGrantTest lingerReading: storage ] under: plan ] ].
	self assert: (writer observation value between: 0 and: 2).
	entries := self entriesOf: log.
	self assert: 2 equals: entries size.
	self assert: (entries at: 2) - (entries at: 1) <= 2.
	self assert: #written equals: (storage at: 1)
]

{ #category : #tests }
ConformanceLocalGrantTest >> testLocalGrantsAppearOnlyAsDiagnostics [
	<conforms: 'F-34.3-091'>
	<conforms: 'F-34.3-433'>
	| shared var leases var grants holderPid |
	"§34.3 'diagnostic grant observations remaining distinct from ordinary authority inspection'
	(§4.16.7: transaction-local grants 'do not create ordinary externally inspectable borrow
	lifecycle events'; §31; ADR-020 I.8): the manager of a shared region lends the whole region,
	with read-only delegation, to an ordinary fork, whose transaction lends the fork's footprint
	read-only to its member — a transaction-local grant. While the member holds it,
	RuntimeDiagnostics leases lists it with the class #transactionLocal beside the fork's
	#ordinary lease, while the manager's ordinary inspection, SharedRegion >> grants
	(regionGrants), lists the fork's ordinary grant alone — held by the fork —: no record of the
	transaction-local one. The browser's leg is WS-E7's (browser_check.py --attempts)."
	ConformanceTransactionLocalCase named: 'manager091'.
	shared := SharedRegion create.
	shared allocateDuring: [ Array new: 2 ].
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceLocalGrantTest subLend: authority leases first footprint tag: '091' ]
			under: (BorrowRequest exclusive: shared control wholeRegionFootprint delegation: #readOnly).
		Checkpoint await: #memberHolds091.
		leases := RuntimeDiagnostics leases.
		grants := shared grants.
		ConformanceTransactionLocalCase note: #managerInspected091.
		scope join ].
	holderPid := ((self notesBeginningWith: 'holderPid091 ') first substrings: ' ') last.
	self deny: holderPid = 'nil'.
	self assert: 1 equals: (leases count: [ :row | (row at: 2) == #transactionLocal ]).
	self assert: (leases anySatisfy: [ :row | (row at: 2) == #ordinary and: [ (row at: 4) printString = holderPid ] ]).
	self assert: 1 equals: grants size.
	self assert: holderPid equals: (grants first at: 3) printString
]

{ #category : #tasks }
ConformanceLocalGrantTest class >> publishInto: aDatum and: aRange [
	"F-34.3-428's other execution: one transaction rewrites the cell and the range, once the lender
	has read the cell."
	self named: 'publisher428'.
	Checkpoint reach: #publisherBegins428.
	Transaction atomic: [ aDatum at: 1 put: 1. aRange at: 1 put: 1. aRange at: 2 put: 1 ].
	Checkpoint reach: #published428.
	^ #published
]

{ #category : #tests }
ConformanceLocalGrantTest >> testALentRangeNeverJoinsAnEarlierRead [
	"A part of F-34.3-428: the storage is lent as a whole here, since no part of one can be lent yet (a
	known deviation, #'lending a part of a shared storage'). §34.3 'a transaction that has read a shared cell, then lends a range of shared storage to a
	closed child under a transaction-local grant, after a publication of another execution rewrote
	both the cell and the range: the child never continuing with both the earlier datum and the
	range's new contents (§3.4.1)' ('The reads that the transaction family makes under the grant are
	therefore validated against that view like its other shared reads'), order lendAfterAPublication:
	the transaction is held between its read and its operation while the other one commits. The
	attempt that read the old datum is discarded, and a child that goes on after its reads of the
	range has found the datum's state in it, under a read-only and an exclusive grant; the second
	attempt has both new. So with a registered range of the storage's slots as with the whole of it
	(§4.14.1)."
	{
		[ :control | BorrowRequest readOnly: (control registerRangeFrom: 1 length: 2) ].
		[ :control | BorrowRequest exclusive: (control registerRangeFrom: 1 length: 2) ].
		[ :control | BorrowRequest readOnly: control footprint ].
		[ :control | BorrowRequest exclusive: control footprint ] } do: [ :request |
		| control range datum plan script pairs |
		control := SharedStorage managedSize: 3 initial: 0.
		range := control readWrite.
		datum := self newCell: 0.
		plan := request value: control.
		script := ScheduleScript named: #lendAfterAPublication.
		script checkpoint: #datumRead428 for: 'lender428' occurrence: 1.
		script checkpoint: #publisherBegins428 for: 'publisher428' occurrence: 1.
		script checkpoint: #published428 for: 'publisher428' occurrence: 1.
		script order: #datumRead428 before: #publisherBegins428.
		script checkpoint: #lends428 for: 'lender428' occurrence: 1.
		script order: #published428 before: #lends428.
		self runSchedule: script during: [
			| publisher answers |
			ConformanceTransactionLocalCase named: 'lender428'.
			publisher := Task execute: [ ConformanceLocalGrantTest publishInto: datum and: range ].
			answers := Transaction atomic: [
				| read |
				read := datum at: 1.
				Checkpoint reach: #datumRead428.
				Checkpoint reach: #lends428.
				(#(1)
					parallelCollect: [ :i |
						| found |
						found := (range at: 1) + (range at: 2).
						ConformanceTransactionLocalCase note: 'pair428 ' , read printString , ' ' , found printString.
						{ read. found } ]
					under: plan) first ].
			publisher observation value.
			self assert: #(1 2) asArray equals: answers ].
		pairs := self notesBeginningWith: 'pair428 '.
		self assert: 2 equals: (self arrivalsAt: #datumRead428).
		self assert: pairs notEmpty.
		self assert: (pairs allSatisfy: [ :each | each == #'pair428 1 2' or: [ each == #'pair428 0 0' ] ]) ]
]
