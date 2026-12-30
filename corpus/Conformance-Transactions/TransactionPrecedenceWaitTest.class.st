"Who waits for the token of a transaction that conflicts keep discarding, and who wakes them (spec
§16.8.2, §27.2; ADR-019's amendment 'A bound on the discards of a transaction'). These tests are the
runtime's own: the specification leaves the way open.

The process named 'first' runs a transaction whose first 16 attempts a neighbour's writes discard.
Attempt 17 has the token. It takes many steps and then waits for a borrow, so it gives the token
back, and as many steps must run before the next pause. When the borrow returns, the process stands
at its retry point and waits for its next pause, wait kind #precedence. Nobody else spins then, so
what is owed is paid by the steps of the test alone, and it is far more than the few that the test
needs for its next move: that the process waits, and what comes next, does not depend on time.

The tests of the second part (category 'tests - lendings') are about who goes first where the
transaction with the token lends a storage behind which somebody waits (§4.16.6; ADR-020 I.5): an
ordinary access that waited before the transaction began, also when a mark held it back in between,
and an older transaction."
Class {
	#name : #TransactionPrecedenceWaitTest,
	#superclass : #ConformanceTransactionCase,
	#instVars : [ 'tasks' ],
	#category : 'Conformance-Transactions'
}

{ #category : #waiting }
TransactionPrecedenceWaitTest class >> until: aString waitsOn: aSymbol [
	"Yield until the process named aString waits, and for aSymbol. Every look copies what it reads, so
	there is one for eight turns."
	[ self is: aString waitingOn: aSymbol ] whileFalse: [ 8 timesRepeat: [ Processor yield ] ]
]

{ #category : #waiting }
TransactionPrecedenceWaitTest class >> until: aSymbol passed: aNumber [
	"Yield until aSymbol has been passed aNumber times. Every look copies the trace: one for eight turns."
	[ (ConformanceProgressTest passesOf: aSymbol) >= aNumber ]
		whileFalse: [ 8 timesRepeat: [ Processor yield ] ]
]

{ #category : #tasks }
TransactionPrecedenceWaitTest class >> write: bytes in: attemptSymbol note: changeSymbol after: startSymbol [
	"Once in each of the first 16 attempts, write the neighbour of element 1. Parked until
	startSymbol has been passed."
	Checkpoint await: startSymbol.
	1 to: 16 do: [ :k |
		self until: attemptSymbol passed: k.
		bytes at: 2 put: k.
		self note: changeSymbol ].
	^ #written
]

{ #category : #tasks }
TransactionPrecedenceWaitTest class >> first: bytes awaiting: lent [
	"The transaction of the class comment; lent is the storage it waits for, so it begins once that is
	lent (lend:untilTheFirstWaitsAfter:): a loan that came after attempt 17 would find nobody waiting.
	Answer the number of the attempt that was published."
	Processor activeProcess name: 'first'.
	Checkpoint await: #isLent.
	self note: #firstBegins.
	^ Transaction atomic: [ | old k |
		old := bytes at: 1.
		self note: #attemptA.
		k := ConformanceProgressTest passesOf: #attemptA.
		k <= 16
			ifTrue: [ self until: #changedA passed: k ]
			ifFalse: [
				k = 17 ifTrue: [
					ConformanceProgressTest work: 3600.
					self note: #waits ].
				lent awaitAt: 1 ].
		bytes at: 1 put: old + 1.
		k ]
]

{ #category : #tasks }
TransactionPrecedenceWaitTest class >> second: bytes [
	"A transaction that shares nothing with the first one. Its first 16 attempts are discarded too, so
	it asks for the token; nobody disturbs it after that."
	self note: #secondBegins.
	^ Transaction atomic: [ | old k |
		old := bytes at: 1.
		self note: #attemptB.
		k := ConformanceProgressTest passesOf: #attemptB.
		k <= 16 ifTrue: [ self until: #changedB passed: k ].
		bytes at: 1 put: old + 1.
		k ]
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> storageIn: anExchange at: anInteger [
	"A storage of one cell that the running process alone may lend; anExchange passes a reference to it
	on. Answer { the reference. the footprint }."
	| control reference |
	control := SharedStorage managedSize: 1 initial: 0.
	reference := control readWrite.
	anExchange at: anInteger put: reference.
	^ { reference. control footprint }
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> attempt: aString of: bytes lending: aBlock [
	"The body of a transaction whose first 16 attempts a neighbour's writes discard. The others evaluate
	aBlock with their number. Answer the number."
	| old k |
	old := bytes at: 1.
	self note: 'attempt' , aString.
	k := ConformanceProgressTest passesOf: ('attempt' , aString) asSymbol.
	k <= 16
		ifTrue: [ self until: ('changed' , aString) asSymbol passed: k ]
		ifFalse: [ aBlock value: k ].
	bytes at: 1 put: old + 1.
	^ k
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> discard: aString over: bytes [
	"The neighbour's writes for attempt:of:lending:."
	1 to: 16 do: [ :k |
		self until: ('attempt' , aString) asSymbol passed: k.
		bytes at: 2 put: k.
		self note: 'changed' , aString ].
	^ #written
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> lateWriterIn: anExchange at: anInteger lentBy: aString [
	"The process 'late' writes the cell of storage anInteger in anExchange once the process aString has
	lent it."
	Processor activeProcess name: 'late'.
	Checkpoint await: ('lent' , aString) asSymbol.
	self note: #goes.
	(anExchange at: anInteger) awaitAt: 1 put: 7.
	self note: #wrote.
	^ #written
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> lendJustReturned: bytes in: anExchange [
	"The process 'lender' runs two transactions that lend one storage. The first one ends when 'late'
	waits for it, the second begins when that one has been woken and stands before its write. Answer the
	number of the attempt that was published, and what it read in the cell."
	| storage answer |
	Processor activeProcess name: 'lender'.
	storage := self storageIn: anExchange at: 1.
	Transaction atomic: [
		#(1)
			parallelDo: [ :i |
				self note: #lentlender.
				self until: 'late' waitsOn: #access ]
			under: (BorrowRequest exclusive: (storage at: 2)) ].
	self until: 'late' waitsOn: #checkpoint.
	answer := Transaction atomic: [ | k |
		k := self attempt: 'A' of: bytes lending: [ :n |
			#(1) parallelDo: [ :i | i ] under: (BorrowRequest exclusive: (storage at: 2)) ].
		{ k. (storage at: 1) at: 1 } asLiteralArray ].
	self note: #publishedlender.
	^ answer
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> lendByTurns: aString over: bytes in: anExchange wanted: wantedString [
	"The process aString, which is 'one' or 'two', runs three transactions that lend its storage, each
	with the token in the end, and by turns with those of the other one: the last attempt that is
	discarded waits until it is this one's turn. Each lending of wantedString, whose storage 'late'
	writes, lasts until 'late' waits for it, stands before its write, or has written."
	| storage other |
	Processor activeProcess name: aString.
	other := aString = 'one' ifTrue: [ 'two' ] ifFalse: [ 'one' ].
	storage := self storageIn: anExchange at: (#('one' 'two') indexOf: aString).
	1 to: 3 do: [ :round | | turn |
		turn := aString = 'one' ifTrue: [ round - 1 ] ifFalse: [ round ].
		Transaction atomic: [ | old k |
			old := bytes at: 1.
			self note: 'attempt' , aString , round printString.
			k := ConformanceProgressTest passesOf: ('attempt' , aString , round printString) asSymbol.
			k <= 16
				ifTrue: [
					self until: ('changed' , aString , round printString) asSymbol passed: k.
					k = 16 ifTrue: [ self until: ('published' , other) asSymbol passed: turn ] ]
				ifFalse: [
					#(1)
						parallelDo: [ :i |
							self note: 'lent' , aString.
							aString = wantedString ifTrue: [ self untilLateIsAtItsWrite ] ]
						under: (BorrowRequest exclusive: (storage at: 2)) ].
			bytes at: 1 put: old + 1 ].
		self note: 'published' , aString ].
	^ #done
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> untilLateIsAtItsWrite [
	"Yield until the process 'late' waits for a storage, or stands before its write, or has written."
	[
		(ConformanceProgressTest passesOf: #wrote) > 0 or: [
			(ConformanceProgressTest passesOf: #goes) > 0
				and: [ (self is: 'late' waitingOn: #access) or: [ self is: 'late' waitingOn: #checkpoint ] ] ] ]
		whileFalse: [ 8 timesRepeat: [ Processor yield ] ]
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> let: heldString goOnce: aString waitsOrPublished: aNumber [
	"Let the process heldString go on, whom the script holds until #mayGo: once the process aString waits
	for it, or has been published aNumber times without."
	self until: heldString waitsOn: #checkpoint.
	[
		(ConformanceProgressTest passesOf: ('published' , aString) asSymbol) = aNumber
			or: [ self is: aString waitingOn: #access ] ]
		whileFalse: [ 8 timesRepeat: [ Processor yield ] ].
	Checkpoint reach: #mayGo
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> lendTwice: bytes in: anExchange [
	"A transaction that has the token in attempt 17 and lends its storage two times; the first of these
	lendings lasts until the process 'older' waits for it. Answer the number of the attempt that was
	published, and what it read in the cell."
	| storage answer |
	Processor activeProcess name: 'holder'.
	storage := self storageIn: anExchange at: 1.
	answer := Transaction atomic: [ | k |
		k := self attempt: 'A' of: bytes lending: [ :n |
			#(1)
				parallelDo: [ :i |
					self note: #lentOnce.
					n = 17 ifTrue: [ self until: 'older' waitsOn: #access ] ]
				under: (BorrowRequest exclusive: (storage at: 2)).
			#(1) parallelDo: [ :i | i ] under: (BorrowRequest exclusive: (storage at: 2)) ].
		{ k. (storage at: 1) at: 1 } asLiteralArray ].
	self note: #publishedholder.
	^ answer
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> olderWritingIn: anExchange [
	"A transaction of the process 'older' that writes the storage of 'holder' once that one is lent."
	Processor activeProcess name: 'older'.
	Transaction atomic: [
		self note: #olderBegins.
		self until: #lentOnce passed: 1.
		(anExchange at: 1) at: 1 put: 9 ].
	^ #published
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> olderLendingIn: anExchange round: aString [
	"A transaction of the process 'older' that lends its storage until the process 'holder' waits for it,
	and then writes the storage of that one."
	| storage |
	Processor activeProcess name: 'older' , aString.
	storage := self storageIn: anExchange at: 1.
	Transaction atomic: [
		self note: 'olderBegins' , aString.
		#(1)
			parallelDo: [ :i |
				self note: 'olderLent' , aString.
				self until: 'holder' , aString waitsOn: #access ]
			under: (BorrowRequest exclusive: (storage at: 2)).
		(anExchange at: 2) at: 1 put: 9 ].
	^ #published
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> holderLending: bytes in: anExchange round: aString [
	"A transaction of the process 'holder' that in attempt 17, with the token, lends its storage to a
	member that reads the storage of 'older'. Answer the number of the attempt that was published, and
	what it read in its own storage."
	| storage |
	Processor activeProcess name: 'holder' , aString.
	storage := self storageIn: anExchange at: 2.
	Checkpoint await: ('olderLent' , aString) asSymbol.
	^ Transaction atomic: [ | k |
		k := self attempt: aString of: bytes lending: [ :n |
			#(1)
				parallelDo: [ :i |
					self note: 'lentOne' , aString.
					(anExchange at: 1) at: 1 ]
				under: (BorrowRequest exclusive: (storage at: 2)) ].
		{ k. (storage at: 1) at: 1 } asLiteralArray ]
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> read: anObject [
	"The first element of an Array, by a primitive, or the left field of a pair, by an instruction."
	^ anObject isArray ifTrue: [ anObject at: 1 ] ifFalse: [ anObject left ]
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> write: aValue in: anObject [
	"Write what read: reads. A primitive and an instruction wait each in a way of its own."
	anObject isArray
		ifTrue: [ anObject at: 1 put: aValue ]
		ifFalse: [ anObject left: aValue ]
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> change: anExchange [
	"The 17 changes of the object in anExchange for holdBackWritersIn:."
	| object |
	Checkpoint await: #made.
	object := anExchange at: 1.
	1 to: 17 do: [ :k |
		self until: #attemptP passed: k.
		self write: k in: object.
		self note: #changedP ].
	^ #written
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> holdBackWritersIn: anExchange [
	"A transaction that reads the object in anExchange. A change of it discards each of the first 17
	attempts, and the last of them has the token. So whoever is about to change the object waits during
	attempt 18, which lasts until #enough. It looks for that seldom: a look costs hundreds of steps, and
	the pause ends after 65536. Answer the number of the attempt that was published."
	| object own |
	Checkpoint await: #made.
	object := anExchange at: 1.
	own := SharedStorage size: 1 initial: 0.
	^ Transaction atomic: [ | k |
		self read: object.
		self note: #attemptP.
		k := ConformanceProgressTest passesOf: #attemptP.
		k <= 17
			ifTrue: [ self until: #changedP passed: k ]
			ifFalse: [
				self note: #holds.
				[ (ConformanceProgressTest passesOf: #enough) > 0 ]
					whileFalse: [ 50 timesRepeat: [ Processor yield ] ] ].
		own at: 1 put: k.
		k ]
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> lateWriterIn: anExchange [
	"The process 'late' writes the object in anExchange once it is lent."
	Processor activeProcess name: 'late'.
	Checkpoint await: #lent.
	self write: 99 in: (anExchange at: 1).
	self note: #wrote.
	^ #written
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> lend: anObject of: aRegion in: anExchange [
	"The process 'lender' runs two transactions that lend anObject. The first one ends when 'late' waits
	for it. The second begins when that one has been woken and a mark holds it back. Answer whether that
	was seen, and what the second one read in anObject."
	| request seen read |
	request := BorrowRequest exclusive: (aRegion registerSubregionContaining: { anObject }).
	anExchange at: 1 put: anObject.
	self note: #made.
	ConformanceProgressTest waitForPass: #holds.
	Transaction atomic: [
		#(1)
			parallelDo: [ :i |
				self note: #lent.
				self until: 'late' waitsOn: #access ]
			under: request ].
	[
		(self is: 'late' waitingOn: #precedence)
			or: [ (ConformanceProgressTest passesOf: #wrote) > 0 ] ]
		whileFalse: [ Processor yield ].
	seen := (ConformanceProgressTest passesOf: #wrote) = 0.
	read := Transaction atomic: [
		#(1) parallelDo: [ :i | i ] under: request.
		self read: anObject ].
	self note: #publishedlender.
	^ { seen. read } asLiteralArray
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> lendAnArrayIn: anExchange [
	| region |
	Processor activeProcess name: 'lender'.
	region := SharedRegion create.
	^ self lend: (region allocateDuring: [ Array with: 0 ]) of: region in: anExchange
]

{ #category : #lendings }
TransactionPrecedenceWaitTest class >> lendAPairIn: anExchange [
	| region |
	Processor activeProcess name: 'lender'.
	region := SharedRegion create.
	^ self
		lend: (region allocateDuring: [ ConformanceTransactionalPair left: 0 right: 0 ])
		of: region
		in: anExchange
]

{ #category : #waiting }
TransactionPrecedenceWaitTest class >> is: aString waitingOn: aSymbol [
	"Whether the process named aString waits, and for aSymbol."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aSymbol ] ] ]
]

{ #category : #running }
TransactionPrecedenceWaitTest >> start: aBlock [
	"A task that evaluates aBlock, cancelled at the end of the test. A cancellation of the test waits
	while the task is started and noted (§8.4), so that it leaves none behind."
	| var task |
	[ ] ensure: [
		task := Task execute: aBlock.
		tasks := (tasks ifNil: [ #() ]) copyWith: task ].
	^ task
]

{ #category : #running }
TransactionPrecedenceWaitTest >> tearDown [
	(tasks ifNil: [ #() ]) do: [ :each | each cancel ]
]

{ #category : #fixtures }
TransactionPrecedenceWaitTest >> sharedBytes [
	^ SharedRegion create allocateDuring: [ ByteBuffer new: 8 ]
]

{ #category : #fixtures }
TransactionPrecedenceWaitTest >> lend: aFootprint untilTheFirstWaitsAfter: aSymbol [
	"Lend aFootprint to a child until aSymbol has been passed and the process 'first' waits for it."
	TaskScope run: [ :scope |
		scope
			fork: [
				TransactionPrecedenceWaitTest note: #isLent.
				TransactionPrecedenceWaitTest until: aSymbol passed: 1.
				TransactionPrecedenceWaitTest until: 'first' waitsOn: #access ]
			under: (BorrowRequest exclusive: aFootprint) ]
]

{ #category : #tests }
TransactionPrecedenceWaitTest >> testWhoWaitsForABorrowKeepsNobodyFromTheToken [
	"The storage is lent once more while the first transaction waits for the token, so it waits for
	that borrow instead. The borrower runs a second transaction, which comes to ask for the token too.
	If the first one, the older, kept its place before it, the two would wait for each other for ever."
	| control lent bytesA bytesB first writerA writerB |
	control := SharedStorage managedSize: 1 initial: 0.
	lent := control readWrite.
	bytesA := self sharedBytes.
	bytesB := self sharedBytes.
	first := self start: [
		TransactionPrecedenceWaitTest first: bytesA awaiting: lent ].
	writerA := self start: [
		TransactionPrecedenceWaitTest write: bytesA in: #attemptA note: #changedA after: #firstBegins ].
	writerB := self start: [
		TransactionPrecedenceWaitTest write: bytesB in: #attemptB note: #changedB after: #secondBegins ].
	self lend: control footprint untilTheFirstWaitsAfter: #waits.
	self assert: #written equals: writerA observation value.
	TransactionPrecedenceWaitTest until: 'first' waitsOn: #precedence.
	TaskScope run: [ :scope |
		scope
			fork: [
				TransactionPrecedenceWaitTest until: 'first' waitsOn: #access.
				TransactionPrecedenceWaitTest second: bytesB ]
			under: (BorrowRequest exclusive: control footprint) ].
	self assert: #written equals: writerB observation value.
	self assert: 1 equals: (bytesB at: 1).
	self assert: first observation value > 17.
	self assert: 1 equals: (bytesA at: 1)
]

{ #category : #tests }
TransactionPrecedenceWaitTest >> testACancelledWaitForTheTokenLeavesNothingBehind [
	"The process is cancelled while it waits for the token. The transaction of its cleanup arrives at
	#atomicBeforeCommit, as every commit does that has not waited for the token."
	| control lent bytes own first writer trace cleanup |
	control := SharedStorage managedSize: 1 initial: 0.
	lent := control readWrite.
	bytes := self sharedBytes.
	own := self newFlag.
	first := self start: [
		[ TransactionPrecedenceWaitTest first: bytes awaiting: lent ] ensure: [
			TransactionPrecedenceWaitTest note: #cleans.
			Transaction atomic: [ own at: 1 put: 1 ].
			TransactionPrecedenceWaitTest note: #cleaned ] ].
	writer := self start: [
		TransactionPrecedenceWaitTest write: bytes in: #attemptA note: #changedA after: #firstBegins ].
	self lend: control footprint untilTheFirstWaitsAfter: #waits.
	self assert: #written equals: writer observation value.
	TransactionPrecedenceWaitTest until: 'first' waitsOn: #precedence.
	first cancel.
	self assert: first awaitOutcome isCancelled.
	self assert: 1 equals: (own at: 1).
	trace := RuntimeDiagnostics checkpointTrace.
	cleanup := trace copyFrom: (trace indexOf: #cleans) to: (trace indexOf: #cleaned).
	self assert: (cleanup includes: #atomicBeforeCommit).
	self assert: 0 equals: (bytes at: 1)
]

{ #category : #'tests - lendings' }
TransactionPrecedenceWaitTest >> testAnAccessThatWaitedBeforeTheTransactionBeganGoesFirst [
	"§4.16.6. An access waits for a lending. That transaction ends, and the access is woken, but the
	script holds it before it writes. A later transaction, with the token in attempt 17, lends the
	storage: the access goes first, and the transaction is published in attempt 18."
	| bytes exchange script |
	bytes := self sharedBytes.
	exchange := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #aWriterJustWoken.
	script checkpoint: #awaitBeforeAccess for: 'late' occurrence: 1.
	script checkpoint: #mayGo.
	script order: #mayGo before: #awaitBeforeAccess.
	self runSchedule: script during: [ | discarder late lender |
		discarder := self start: [ TransactionPrecedenceWaitTest discard: 'A' over: bytes ].
		late := self start: [
			TransactionPrecedenceWaitTest lateWriterIn: exchange at: 1 lentBy: 'lender' ].
		lender := self start: [ TransactionPrecedenceWaitTest lendJustReturned: bytes in: exchange ].
		self assert: #written equals: discarder observation value.
		TransactionPrecedenceWaitTest let: 'late' goOnce: 'lender' waitsOrPublished: 1.
		self assert: #written equals: late observation value.
		self assert: #(18 7) equals: lender observation value ]
]

{ #category : #running }
TransactionPrecedenceWaitTest >> assertAWriterHeldBackGoesFirst: aSelector [
	"The process 'lender' lends an object by aSelector. Its second transaction began after 'late' had
	begun to wait, so it waits for the write, and the pause that holds the write back ends only then."
	| exchange pauser changer late lender answer |
	exchange := SharedStorage size: 1 initial: nil.
	pauser := self start: [ TransactionPrecedenceWaitTest holdBackWritersIn: exchange ].
	changer := self start: [ TransactionPrecedenceWaitTest change: exchange ].
	late := self start: [ TransactionPrecedenceWaitTest lateWriterIn: exchange ].
	lender := self start: [ TransactionPrecedenceWaitTest perform: aSelector with: exchange ].
	self assert: #written equals: changer observation value.
	TransactionPrecedenceWaitTest until: #holds passed: 1.
	[
		(TransactionPrecedenceWaitTest is: 'lender' waitingOn: #access)
			or: [ (ConformanceProgressTest passesOf: #publishedlender) > 0 ] ]
		whileFalse: [ Processor yield ].
	TransactionPrecedenceWaitTest note: #enough.
	answer := lender observation value.
	self assert: 99 equals: (answer at: 2).
	self assert: #written equals: late observation value.
	self assert: pauser observation value >= 18.
	(RuntimeDiagnostics workers at: 1) = #reference ifTrue: [
		self assert: (answer at: 1).
		self assert: 18 equals: pauser observation value ]
]

{ #category : #'tests - lendings' }
TransactionPrecedenceWaitTest >> testAPrimitivesWriteThatAMarkHoldsBackKeepsItsPlace [
	"§4.16.6. A write waits for a lending. When that has returned, a transaction with the token holds the
	write back. A transaction that began later lends the object: the write still goes first. On several
	workers the pause may end early, by its steps, and the write goes at once; the reference executor
	shows the wait."
	self assertAWriterHeldBackGoesFirst: #lendAnArrayIn:
]

{ #category : #'tests - lendings' }
TransactionPrecedenceWaitTest >> testAnInstructionsWriteThatAMarkHoldsBackKeepsItsPlace [
	"As above for a store into an instance variable."
	self assertAWriterHeldBackGoesFirst: #lendAPairIn:
]

{ #category : #'tests - lendings' }
TransactionPrecedenceWaitTest >> testTransactionsThatTakeTheTokenByTurnsLetAnAccessGo [
	"§4.16.6. Two processes take the token by turns, three times each, and lend their storages with it.
	A third writes one of the storages. It waits for the lending that it met and for no later
	transaction, whoever has the token meanwhile: that storage's lender is published once between."
	#('one' 'two') do: [ :each | self assertAnAccessGoesBetweenTheTurnsOf: each ]
]

{ #category : #running }
TransactionPrecedenceWaitTest >> assertAnAccessGoesBetweenTheTurnsOf: aString [
	"The process 'late' writes the storage of aString, which is 'one' or 'two'. The script holds the
	write until its lender waits for it, or has been published three times without."
	| exchange script trace between |
	exchange := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #theTokenByTurns.
	script checkpoint: #awaitBeforeAccess for: 'late' occurrence: 1.
	script checkpoint: #mayGo.
	script order: #mayGo before: #awaitBeforeAccess.
	self runSchedule: script during: [ | late lenders |
		late := self start: [
			TransactionPrecedenceWaitTest
				lateWriterIn: exchange
				at: (#('one' 'two') indexOf: aString)
				lentBy: aString ].
		lenders := #('one' 'two') collect: [ :name | | bytes |
			bytes := self sharedBytes.
			self start: [
				1 to: 3 do: [ :round |
					TransactionPrecedenceWaitTest discard: name , round printString over: bytes ] ].
			self start: [
				TransactionPrecedenceWaitTest
					lendByTurns: name
					over: bytes
					in: exchange
					wanted: aString ] ].
		TransactionPrecedenceWaitTest let: 'late' goOnce: aString waitsOrPublished: 3.
		self assert: #written equals: late observation value.
		lenders do: [ :each | self assert: #done equals: each observation value ] ].
	trace := RuntimeDiagnostics checkpointTrace.
	between := trace copyFrom: (trace indexOf: #goes) to: (trace indexOf: #wrote).
	self assert: 1 equals: (between occurrencesOf: ('published' , aString) asSymbol).
	self
		assert: #(publishedone publishedtwo publishedone publishedtwo publishedone publishedtwo) asArray
		equals: (trace select: [ :each | each = #publishedone or: [ each = #publishedtwo ] ]) asArray
]

{ #category : #'tests - lendings' }
TransactionPrecedenceWaitTest >> testTheTokensHolderPassesNoOlderTransaction [
	"§4.16.6. The transaction has the token in attempt 17 and lends a storage two times. During the first
	lending an older transaction comes to write it, and waits; the script holds its next attempt. The
	second lending is behind that one, whose write the transaction finds in attempt 18."
	| bytes exchange script |
	bytes := self sharedBytes.
	exchange := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #anOlderOneJustWoken.
	script checkpoint: #olderBegins for: 'older' occurrence: 2.
	script checkpoint: #mayGo.
	script order: #mayGo before: #olderBegins.
	self runSchedule: script during: [ | older discarder holder |
		older := self start: [ TransactionPrecedenceWaitTest olderWritingIn: exchange ].
		TransactionPrecedenceWaitTest until: #olderBegins passed: 1.
		discarder := self start: [ TransactionPrecedenceWaitTest discard: 'A' over: bytes ].
		holder := self start: [ TransactionPrecedenceWaitTest lendTwice: bytes in: exchange ].
		TransactionPrecedenceWaitTest let: 'older' goOnce: 'holder' waitsOrPublished: 1.
		self assert: #(18 9) equals: holder observation value.
		self assert: #written equals: discarder observation value.
		self assert: #published equals: older observation value ]
]

{ #category : #lendings }
TransactionPrecedenceWaitTest >> roundOfAHolderAndAnOlderOne: aString [
	"Both transactions are published. Answer the holder's attempt that was, what it read in its own storage,
	the older one's attempts, and how many of the holder's lent."
	| bytes exchange older holder discarder published |
	bytes := self sharedBytes.
	exchange := SharedStorage size: 2 initial: nil.
	discarder := self start: [ TransactionPrecedenceWaitTest discard: aString over: bytes ].
	holder := self start: [ TransactionPrecedenceWaitTest holderLending: bytes in: exchange round: aString ].
	TransactionPrecedenceWaitTest until: 'holder' , aString waitsOn: #checkpoint.
	older := self start: [ TransactionPrecedenceWaitTest olderLendingIn: exchange round: aString ].
	published := holder observation value.
	self assert: #published equals: older observation value.
	self assert: #written equals: discarder observation value.
	^ {
		published first.
		published last.
		self arrivalsAt: ('olderBegins' , aString) asSymbol.
		self arrivalsAt: ('lentOne' , aString) asSymbol } asLiteralArray
]

{ #category : #'tests - lendings' }
TransactionPrecedenceWaitTest >> testTheTokensHolderReturnsItsGrantsBeforeItWaits [
	"§4.14.2, §16.9. In attempt 17, with the token, the transaction has lent its storage and needs one that
	an older transaction has lent, and that one needs the first storage next. The attempt is discarded
	and its grant has returned before anybody waits, so both are published: the older one in its first
	attempt. Two places may share an ownership record by coincidence, and either may need an attempt more
	then (§16.7.1; ADR-019 D.1), so one round of three has to go this way."
	| var round var found |
	round := 0.
	[
		round := round + 1.
		found := self roundOfAHolderAndAnOlderOne: round printString.
		found = #(18 9 1 2) or: [ round = 3 ] ] whileFalse.
	self assert: #(18 9 1 2) equals: found
]
