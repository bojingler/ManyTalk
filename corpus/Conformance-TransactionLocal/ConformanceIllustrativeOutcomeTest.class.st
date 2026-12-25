"The required illustrative outcome of §34.3 and the retry that settles children first (spec
§34.3 'Required illustrative outcome', §4.16.5–4.16.6, §16.1, §16.5; ADR-020 E.3, I.4–I.6, I.9,
R.1, R.5): A starts a transaction whose parallelDo: lends a SharedStorage read-only to its member,
B attempts an otherwise authorized ordinary write, and A retries — forced by R.5's trigger — or
aborts: (1) B's write does not touch the storage while the grant lives, (2) B gets no
OwnershipError, (3) B waits, (4) A's retry or abort settles the member and returns the grant
before B proceeds, (5) B then writes (R-34.3-01, orders illustrativeOutcomeRetry and
illustrativeOutcomeAbort); and a retry forced while a member holds an exclusive transaction-local
grant and a writer waits, whose doom, member discard and grant return precede the write, which
precedes the retried operation's grant (F-34.3-025, order retrySettlesChildrenFirst). A is the
test process, the storage's manager; B and the driver of the trigger are tasks
(ConformanceTransactionLocalCase).

Written by WS-D6's round 1; every test skipped until WS-F4.1 and WS-A10.2 had merged, and runs
since."
Class {
	#name : #ConformanceIllustrativeOutcomeTest,
	#superclass : #ConformanceTransactionLocalCase,
	#category : 'Conformance-TransactionLocal'
}

{ #category : #callbacks }
ConformanceIllustrativeOutcomeTest class >> exclusiveMember: aRole writing: aReference trigger: aTrigger tag: aString [
	"F-34.3-025's member, holding an exclusive transaction-local grant of aReference's storage: as
	ConformanceTransactionLocalCase member:reading:trigger:tag:, writing its own value into the
	cell — tentatively — before it is held after its read and reads the trigger."
	| parked value |
	ConformanceTransactionLocalCase named: aRole.
	ConformanceTransactionLocalCase note: 'memberHolds' , aString.
	parked := ConformanceTransactionLocalCase awaitAccessWaitOf: 'writer' , aString orNote: ('writerWrote' , aString) asSymbol.
	ConformanceTransactionLocalCase note: 'writerParked' , aString , ' ' , parked printString.
	value := aReference at: 1.
	ConformanceTransactionLocalCase note: 'memberSaw' , aString , ' ' , value printString.
	aReference at: 1 put: #member.
	Checkpoint reach: ('memberRead' , aString) asSymbol.
	aTrigger at: 1.
	^ value
]

{ #category : #running }
ConformanceIllustrativeOutcomeTest >> illustrativeOrder: aSymbol tag: aString aborting: aBoolean [
	"R-34.3-01's scenario under the order aSymbol: A — the test process, named 'manager<aString>' —
	reads the trigger and runs parallelDo: over one member that holds a read-only
	transaction-local grant of the storage; B, the writer, begins once the member holds it. With
	aBoolean false the driver writes the trigger while the member is held after its read: A
	retries. With aBoolean true the member fails once B waits: A aborts. Answers { what A's
	transaction answered or #aborted. B's answer. the storage's cell. the log's entries }."
	| control storage trigger plan log script var outcome var answer |
	ConformanceTransactionLocalCase named: 'manager' , aString.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	trigger := self newCell: 0.
	plan := BorrowRequest readOnly: control footprint.
	log := self newLog.
	script := ScheduleScript named: aSymbol.
	script checkpoint: ('memberHolds' , aString) asSymbol for: 'member' , aString occurrence: 1.
	script checkpoint: ('writerBegins' , aString) asSymbol for: 'writer' , aString.
	script order: ('memberHolds' , aString) asSymbol before: ('writerBegins' , aString) asSymbol.
	aBoolean ifFalse: [
		script checkpoint: ('memberRead' , aString) asSymbol for: 'member' , aString occurrence: 1.
		script checkpoint: ('triggerWritten' , aString) asSymbol.
		script order: ('triggerWritten' , aString) asSymbol before: ('memberRead' , aString) asSymbol.
		script checkpoint: #familyDoomed for: 'member' , aString occurrence: 1 ].
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ ConformanceTransactionLocalCase write: #b into: storage tag: aString log: log ].
		aBoolean ifFalse: [
			Task execute: [ ConformanceTransactionLocalCase writeTrigger: trigger after: ('memberRead' , aString) asSymbol tag: aString ] ].
		outcome := [ Transaction atomic: [
				trigger at: 1.
				#(1) parallelDo: [ :i |
						ConformanceTransactionLocalCase member: 'member' , aString reading: storage trigger: (aBoolean ifTrue: [ nil ] ifFalse: [ trigger ]) tag: aString.
						aBoolean ifTrue: [ Error signal: 'A aborts' ] ]
					under: plan.
				#committed ] ]
			on: CollectionFailure, TransactionFailure
			do: [ :e | e return: #aborted ].
		answer := writer observation value ].
	^ { outcome. answer. storage at: 1. self entriesOf: log }
]

{ #category : #tests }
ConformanceIllustrativeOutcomeTest >> testTheIllustrativeOutcomeWhenTheTransactionRetries [
	<conforms: 'R-34.3-01'>
	| results |
	"§34.3 'Required illustrative outcome', order illustrativeOutcomeRetry (ADR-020 I.9; R.5's
	trigger): A's transaction-local read-only borrow against B's otherwise authorized ordinary
	write, A retrying. (1) While the grant lives B's write does not touch the storage: the member
	reads the value from before it. (2) B gets no OwnershipError: its write answers #ok. (3) B
	waits: the member sees it parked on #access. (4) A's retry settles the member and returns the
	grant before B proceeds: #familyDoomed and #leaseReturned before B's write. (5) B then writes:
	the cell holds B's value, which the retried member reads, and A commits."
	results := self illustrativeOrder: #illustrativeOutcomeRetry tag: 'R01a' aborting: false.
	self assert: { #committed. #ok. #b. { #ok } } equals: results.
	self assert: #(#'memberSawR01a #before' #'memberSawR01a #b') asArray equals: (self notesBeginningWith: 'memberSawR01a ').
	self assert: 1 equals: (self arrivalsAt: #'writerParkedR01a true').
	self assertPassOf: #familyDoomed occurrence: 1 before: #leaseReturned occurrence: 1.
	self assertPassOf: #leaseReturned occurrence: 1 before: #writerWroteR01a occurrence: 1
]

{ #category : #tests }
ConformanceIllustrativeOutcomeTest >> testTheIllustrativeOutcomeWhenTheTransactionAborts [
	<conforms: 'R-34.3-01'>
	| results |
	"§34.3 'Required illustrative outcome', order illustrativeOutcomeAbort (ADR-020 I.9): the same
	borrow and write, A aborting — its member fails while B waits. (1) to (3) as in the retry; (4)
	A's abort settles the member — its failure established, its grant returned — before B proceeds;
	(5) B then writes, with no OwnershipError, and A's transaction is aborted."
	results := self illustrativeOrder: #illustrativeOutcomeAbort tag: 'R01b' aborting: true.
	self assert: { #aborted. #ok. #b. { #ok } } equals: results.
	self assert: #(#'memberSawR01b #before') asArray equals: (self notesBeginningWith: 'memberSawR01b ').
	self assert: 1 equals: (self arrivalsAt: #'writerParkedR01b true').
	self assertPassOf: #childEstablished occurrence: 1 before: #writerWroteR01b occurrence: 1.
	self assertPassOf: #leaseReturned occurrence: 1 before: #writerWroteR01b occurrence: 1
]

{ #category : #tests }
ConformanceIllustrativeOutcomeTest >> testARetrySettlesChildrenBeforeRestoringAuthority [
	<conforms: 'F-34.3-025'>
	| control storage trigger plan log script var answers performing |
	"§34.3 'transaction retry settling children before restoring borrowed authority', order
	retrySettlesChildrenFirst (§16.5 'Internal conflict recovery: 1. Stops affected descendants';
	§4.16.5 'parent retry first stops affected children and returns their grants'; 'rollback
	restores authority only after discarded executions can no longer use it'; ADR-020 E.3, I.5,
	I.6): a member holds an exclusive transaction-local grant of the storage and writes it
	tentatively; an ordinary writer waits; the trigger forces a retry. #familyDoomed, the member's
	discard — its write never reaches the cell — and #leaseReturned precede the writer's write,
	which — its performing #awaitBeforeAccess, right before it — precedes the retried operation's
	grant (#collectionAdmitted; the writer's registration in the storage's pending count holds the
	retried admission back until its access has its verdict, ADR-020 I.5): the retried member reads
	the writer's value, then writes its own, which the commit publishes."
	ConformanceTransactionLocalCase named: 'manager025'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	trigger := self newCell: 0.
	plan := BorrowRequest exclusiveEach: { control footprint }.
	log := self newLog.
	script := ScheduleScript named: #retrySettlesChildrenFirst.
	script checkpoint: #memberHolds025 for: 'member025' occurrence: 1.
	script checkpoint: #writerBegins025 for: 'writer025'.
	script order: #memberHolds025 before: #writerBegins025.
	script checkpoint: #memberRead025 for: 'member025' occurrence: 1.
	script checkpoint: #triggerWritten025.
	script order: #triggerWritten025 before: #memberRead025.
	script checkpoint: #familyDoomed for: 'member025' occurrence: 1.
	script checkpoint: #collectionAdmitted for: 'manager025' occurrence: 2.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ ConformanceTransactionLocalCase write: #writer into: storage tag: '025' log: log ].
		Task execute: [ ConformanceTransactionLocalCase writeTrigger: trigger after: #memberRead025 tag: '025' ].
		answers := Transaction atomic: [
			trigger at: 1.
			#(1) parallelCollect: [ :i |
					ConformanceIllustrativeOutcomeTest exclusiveMember: 'member025' writing: storage trigger: trigger tag: '025' ]
				under: plan ].
		self assert: #ok equals: writer observation value ].
	self assert: #(#writer) asArray equals: answers.
	self assert: #member equals: (storage at: 1).
	self assert: { #ok } equals: (self entriesOf: log).
	self assert: #(#'memberSaw025 #before' #'memberSaw025 #writer') asArray equals: (self notesBeginningWith: 'memberSaw025 ').
	self assertPassOf: #familyDoomed occurrence: 1 before: #leaseReturned occurrence: 1.
	self assertPassOf: #leaseReturned occurrence: 1 before: #writerWrote025 occurrence: 1.
	performing := self lastIndexOf: #awaitBeforeAccess before: (self indexOf: #writerWrote025 occurrence: 1).
	self assert: (performing > 0 and: [ performing < (self indexOf: #collectionAdmitted occurrence: 2) ])
]
