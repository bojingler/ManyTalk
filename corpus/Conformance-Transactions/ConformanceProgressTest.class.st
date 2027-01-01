"The progress of a transaction that conflicts keep discarding (spec §16.8; ADR-019's amendment 'A
bound on the discards of a transaction'; the §34.3 bullets of transaction progress). A discard whose
cause lies in the implementation - here a tracking unit of 64 bits that several bytes of one object
share - is permitted, but only finitely many follow one another.

The rows:

- F-34.3-429: other processes write the neighbours of what the transaction reads and writes without a
  pause; the transaction publishes all the same.
- F-34.3-431: a stated number of such discards, then the publication, which nothing in the
  application shows.

The runtime's way there, which the specification leaves open: after 16 discards the transaction
holds back whoever is about to change what discarded it since (wait kind #precedence), and everybody
else goes on; when that does not suffice it runs alone. Either ends with the transaction, when it
waits for somebody, and after a number of steps that doubles.

- The disturber is a process named 'disturber'. Attempt k of the transaction reads, notes #attempt,
  waits until the disturber has made its k-th change, noted #disturbed, or waits itself for the
  transaction, and commits: each change discards one attempt. The neighbour is another byte of the
  same ByteBuffer in the same unit, in a shared region (ADR-019 D.1).
- The 17th discard is the first whose cause is held back, so the disturber waits from attempt 18 on.
  Where each of its changes has a cause of its own, holding back does not suffice, and attempt 33 at
  the latest runs alone.
- A pause also ends after its steps, so a test never relies on one that lasts: whatever ends it, the
  attempt is discarded once more, and the next one waits for the next change.
- The transaction does not park at a checkpoint, since one that waits gives its pause up. It waits by
  yields, and the notes are passes no script holds."
Class {
	#name : #ConformanceProgressTest,
	#superclass : #ConformanceTransactionCase,
	#instVars : [ 'tasks' ],
	#category : 'Conformance-Transactions'
}

{ #category : #tasks }
ConformanceProgressTest class >> writeNeighbour: anObject from: index until: aFlag atMost: aNumber [
	"Write element index of anObject over and over until aFlag is set; answer whether it was before
	aNumber writes were done."
	1 to: aNumber do: [ :i |
		(aFlag at: 1) = 0 ifFalse: [ ^ true ].
		anObject at: index put: i \\ 256.
		Processor yield ].
	^ false
]

{ #category : #tasks }
ConformanceProgressTest class >> write: anObject inEachOf: aNumber [
	"Once in each of the first aNumber attempts, between its read and its commit, write element 2 of
	anObject."
	1 to: aNumber do: [ :k |
		Checkpoint await: ('attempt431.' , k printString) asSymbol.
		anObject at: 2 put: k.
		Checkpoint reach: ('neighbour431.' , k printString) asSymbol ].
	^ #written
]

{ #category : #tasks }
ConformanceProgressTest class >> addTen: anObject at: anInteger [
	"Ten transactions that each add one to element anInteger of anObject, with five yields between the
	read and the write."
	10 timesRepeat: [
		Transaction atomic: [ | old |
			old := anObject at: anInteger.
			5 timesRepeat: [ Processor yield ].
			anObject at: anInteger put: old + 1 ] ].
	^ #added
]

{ #category : #notes }
ConformanceProgressTest class >> passesOf: aSymbol [
	"How many times the checkpoint aSymbol was passed, by any process."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #notes }
ConformanceProgressTest class >> discards [
	"How many attempts of the running process's transaction were discarded, for a test beside others that
	write without a pause: their passes drive the older ones out of the checkpoint trace. Nobody else
	has the name of the process."
	| name |
	name := Processor activeProcess name.
	^ (RuntimeDiagnostics attempts detect: [ :row | (row at: 2) = name ]) at: 3
]

{ #category : #waiting }
ConformanceProgressTest class >> isHeldBack: aString [
	"Whether the process named aString waits for a transaction's pause to end."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == #precedence ] ] ]
]

{ #category : #waiting }
ConformanceProgressTest class >> awaitChange: aNumber [
	"Yield until the disturber has made its change number aNumber, or waits for this transaction:
	answer whether it waits. The trace is counted only when it has grown, which keeps the steps of the
	pause few."
	| var seen |
	seen := 0.
	[ true ] whileTrue: [ | size |
		size := RuntimeDiagnostics checkpointTrace size.
		size = seen
			ifTrue: [ (self isHeldBack: 'disturber') ifTrue: [ ^ true ] ]
			ifFalse: [
				seen := size.
				(self passesOf: #disturbed) >= aNumber ifTrue: [ ^ false ] ].
		Processor yield ]
]

{ #category : #waiting }
ConformanceProgressTest class >> waitForPass: aSymbol [
	"Yield until the checkpoint aSymbol has been passed. Every look copies the trace: one for eight turns."
	| var seen |
	seen := 0.
	[ true ] whileTrue: [ | size |
		size := RuntimeDiagnostics checkpointTrace size.
		size = seen ifFalse: [
			seen := size.
			(self passesOf: aSymbol) > 0 ifTrue: [ ^ self ] ].
		8 timesRepeat: [ Processor yield ] ]
]

{ #category : #tasks }
ConformanceProgressTest class >> disturb: aFlag with: aBlock [
	"The disturber: until aFlag is set, evaluate aBlock once in each attempt of the transaction, with
	the number of the change. Answer how many there were."
	| var changes |
	Processor activeProcess name: 'disturber'.
	changes := 0.
	[ (aFlag at: 1) = 0 ] whileTrue: [
		(self passesOf: #attempt) > changes
			ifTrue: [
				changes := changes + 1.
				aBlock value: changes.
				self note: #disturbed ]
			ifFalse: [ Processor yield ] ].
	^ changes
]

{ #category : #tasks }
ConformanceProgressTest class >> increment: anObject whenHeldBack: aBlock [
	"The transaction: add one to element 1 of anObject. Each attempt waits, between its read and its
	write, for the disturber's change; in the attempt in which the disturber waits instead, aBlock is
	evaluated with the attempt's number. Answer the number of the attempt that was published, as the runtime counts
	them: an attempt may be discarded before it notes anything, by a change of a layout for one."
	^ Transaction atomic: [ | old k |
		old := anObject at: 1.
		self note: #attempt.
		k := self passesOf: #attempt.
		(self awaitChange: k) ifTrue: [ aBlock value: k ].
		anObject at: 1 put: old + 1.
		self discards + 1 ]
]

{ #category : #tasks }
ConformanceProgressTest class >> increment: aBuffer whenAlone: aBlock [
	"The transaction whose every discard has a cause of its own (scatterOver:): add one to element 1 of
	aBuffer, after a read of one byte in each of its units. The first 32 attempts are discarded, so
	attempt 33 runs alone; aBlock is evaluated from there on. Answer the number of the attempt that was
	published."
	^ Transaction atomic: [ | old k |
		old := aBuffer at: 1.
		1 to: (aBuffer size // 8) - 1 do: [ :unit | aBuffer at: 8 * unit + 1 ].
		self note: #attempt.
		k := self passesOf: #attempt.
		k < 33
			ifTrue: [ self awaitChange: k ]
			ifFalse: [ aBlock value ].
		aBuffer at: 1 put: old + 1.
		k ]
]

{ #category : #tasks }
ConformanceProgressTest class >> scatterOver: aBuffer until: aFlag [
	"The disturber whose changes fall into another unit of aBuffer each time."
	^ self disturb: aFlag with: [ :k |
		k < (aBuffer size // 8) ifTrue: [ aBuffer at: 8 * k + 2 put: k ] ]
]

{ #category : #tasks }
ConformanceProgressTest class >> after: aSymbol write: aStorage note: anotherSymbol [
	"A process that has nothing to do with the transaction: once aSymbol was passed, write a storage of
	its own and pass anotherSymbol."
	self waitForPass: aSymbol.
	aStorage at: 1 put: anotherSymbol.
	self note: anotherSymbol.
	^ anotherSymbol
]

{ #category : #tasks }
ConformanceProgressTest class >> work: aNumber [
	"Take more than 3 * aNumber steps."
	| var total |
	total := 0.
	1 to: aNumber do: [ :i | total := total + 1 ].
	^ total
]

{ #category : #running }
ConformanceProgressTest >> start: aBlock [
	"A task that evaluates aBlock, cancelled at the end of the test. A cancellation of the test waits
	while the task is started and noted (§8.4), so that it leaves none behind."
	| var task |
	[ ] ensure: [
		task := Task execute: aBlock.
		tasks := (tasks ifNil: [ #() ]) copyWith: task ].
	^ task
]

{ #category : #running }
ConformanceProgressTest >> tearDown [
	(tasks ifNil: [ #() ]) do: [ :each | each cancel ]
]

{ #category : #fixtures }
ConformanceProgressTest >> sharedBytes: aNumber [
	^ SharedRegion create allocateDuring: [ ByteBuffer new: aNumber ]
]

{ #category : #rounds }
ConformanceProgressTest >> publishesBeside: anObject [
	"A transaction adds one to element 1 of anObject, with three yields between its read and its
	write, while a process writes element 2 without a pause. Answer whether the transaction published
	before the writer gave up."
	| published writer |
	published := self newFlag.
	writer := self start: [
		ConformanceProgressTest writeNeighbour: anObject from: 2 until: published atMost: 200000 ].
	Transaction atomic: [ | old |
		old := anObject at: 1.
		3 timesRepeat: [ Processor yield ].
		old = (anObject at: 1) ifFalse: [ self error: 'two views' ].
		anObject at: 1 put: old + 1 ].
	published at: 1 put: 1.
	^ writer observation value
]

{ #category : #tests }
ConformanceProgressTest >> testATransactionPublishesBesideWritersOfItsNeighbours [
	<conforms: 'F-34.3-429'>
	"§34.3 'an outer transaction on storage that no other process accesses publishing while other
	processes continuously write other fields of the same object and other elements of the same
	collection'; §16.8.1: 'Interference is decided by logical locations, whatever the granularity at
	which the implementation tracks accesses'."
	| region bytes array |
	region := SharedRegion create.
	bytes := region allocateDuring: [ ByteBuffer new: 8 ].
	array := region allocateDuring: [ Array with: 0 with: 0 ].
	self assert: (self publishesBeside: array).
	self assert: 1 equals: (array at: 1).
	self assert: (self publishesBeside: bytes).
	self assert: 1 equals: (bytes at: 1)
]

{ #category : #tests }
ConformanceProgressTest >> testStatedDiscardsOfAQuiescentTransactionShowNowhere [
	<conforms: 'F-34.3-431'>
	"§34.3 'a stated number of unattributed discards forced on a quiescent transaction: the
	transaction then publishing, with no application-visible failure, cancellation, or resource
	failure produced by the discards'. Each of the first five attempts waits, between its read and its
	commit, until another process has written the neighbouring byte, which fails its validation. The
	attempts are counted by their notes, which no rollback undoes."
	| bytes answer handled cleanups writer |
	bytes := self sharedBytes: 8.
	handled := self newFlag.
	cleanups := self newFlag.
	writer := self start: [ ConformanceProgressTest write: bytes inEachOf: 5 ].
	answer := [ [ Transaction atomic: [ | k old |
			self class note: #attempted431.
			k := self arrivalsAt: #attempted431.
			old := bytes at: 1.
			k <= 5 ifTrue: [
				Checkpoint reach: ('attempt431.' , k printString) asSymbol.
				Checkpoint await: ('neighbour431.' , k printString) asSymbol ].
			bytes at: 1 put: old + 1.
			#published ] ]
				ensure: [ cleanups at: 1 put: (cleanups at: 1) + 1 ] ]
					on: Exception
					do: [ :e | handled at: 1 put: 1. e pass ].
	self assert: #published equals: answer.
	self assert: 0 equals: (handled at: 1).
	self assert: 1 equals: (cleanups at: 1).
	self assert: 6 equals: (self arrivalsAt: #attempted431).
	self assert: 1 equals: (bytes at: 1).
	self assert: 5 equals: (bytes at: 2).
	self assert: #written equals: writer observation value
]

{ #category : #tests }
ConformanceProgressTest >> testAWriterOfANeighbourIsHeldBackWhileOthersGoOn [
	"§16.8.2. While the writer of the neighbouring byte waits, on #precedence, a process that has
	nothing to do with the transaction writes and passes its checkpoint. The write that was held back
	is performed once the transaction has published."
	| bytes own done disturber other published |
	bytes := self sharedBytes: 8.
	own := self newFlag.
	done := self newFlag.
	disturber := self start: [
		ConformanceProgressTest disturb: done with: [ :k | bytes at: 2 put: k ] ].
	other := self start: [
		ConformanceProgressTest after: #heldBack write: own note: #otherWrote ].
	published := ConformanceProgressTest increment: bytes whenHeldBack: [ :k |
		ConformanceProgressTest note: #heldBack.
		ConformanceProgressTest waitForPass: #otherWrote ].
	done at: 1 put: 1.
	self assert: published >= 18.
	self assert: 1 equals: (bytes at: 1).
	self assert: #otherWrote equals: other observation value.
	self assert: #otherWrote equals: (own at: 1).
	self assert: disturber observation value equals: (bytes at: 2)
]

{ #category : #tests }
ConformanceProgressTest >> testAChangeOfCodeIsHeldBack [
	"§16.8.2, §28.3: every change of code discards an attempt, whatever the attempt uses, so the
	process that binds a global over and over waits like the writer of a neighbour."
	| cell done disturber published |
	cell := self newFlag.
	done := self newFlag.
	disturber := self start: [
		ConformanceProgressTest disturb: done with: [ :k |
			Smalltalk at: #ConformanceProgressProbe put: k ] ].
	published := [ ConformanceProgressTest increment: cell whenHeldBack: [ :k | ] ]
		ensure: [ done at: 1 put: 1 ].
	self assert: published >= 18.
	self assert: 1 equals: (cell at: 1).
	self assert: disturber observation value equals: (Smalltalk at: #ConformanceProgressProbe).
	Smalltalk removeKey: #ConformanceProgressProbe
]

{ #category : #tests }
ConformanceProgressTest >> testAChangeOfALayoutIsHeldBack [
	"§16.8.2, §28.3: so does a change of a class's variables, though the transaction touches nothing of the
	class. Without a pause one after the other, they would never let a transaction through that takes longer
	than one of them."
	| cell done disturber published class changes |
	class := Behavior primDefine: {
		#name -> ('ProgressLayout', (Array new: 1) identityHash printString) asSymbol.
		#superclass -> #IdentityObject.
		#instVars -> #(#first #second).
		#category -> #'Progress-Tests'.
		#package -> #'Progress-Tests' }.
	cell := self newFlag.
	done := self newFlag.
	disturber := self start: [
		ConformanceProgressTest disturb: done with: [ :k |
			Behavior primReshape: {
				#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
				#classes -> { { class. (k odd ifTrue: [ #(#second #first) ] ifFalse: [ #(#first #second) ]) } } } ] ].
	published := [ ConformanceProgressTest increment: cell whenHeldBack: [ :k | ] ]
		ensure: [ done at: 1 put: 1 ].
	self assert: published >= 18.
	self assert: 1 equals: (cell at: 1).
	changes := disturber observation value.
	self
		assert: (changes odd ifTrue: [ #(#second #first) ] ifFalse: [ #(#first #second) ]) asArray
		equals: (class instanceVariableNames collect: [ :each | each asSymbol ]) asArray
]

{ #category : #tests }
ConformanceProgressTest >> testABorrowIsHeldBack [
	"§16.8.2, §4.14.2: a read-only borrow of the storage that begins and ends in every attempt discards
	each one that writes it. Its establishment waits, too."
	| control storage done transaction |
	control := SharedStorage managedSize: 1 initial: 0.
	storage := control readWrite.
	done := self newFlag.
	transaction := self start: [ | published |
		published := Transaction atomic: [ | k |
			storage awaitAt: 1 put: 1.
			ConformanceProgressTest note: #attempt.
			k := ConformanceProgressTest passesOf: #attempt.
			ConformanceProgressTest awaitChange: k.
			k ].
		done at: 1 put: 1.
		published ].
	ConformanceProgressTest disturb: done with: [ :k |
		TaskScope run: [ :scope |
			scope fork: [ nil ] under: (BorrowRequest readOnly: control footprint) ] ].
	self assert: transaction observation value >= 18.
	self assert: 1 equals: (storage at: 1)
]

{ #category : #rounds }
ConformanceProgressTest >> publishesBesideLoansOfAnotherSlot: aSelector [
	"A transaction writes slot 1 of a storage, and in every attempt slot 2 is lent and given back before
	it commits, by the request that aSelector makes. Answer the number of the attempt that published."
	| control storage other done transaction |
	control := SharedStorage managedSize: 2 initial: 0.
	storage := control readWrite.
	other := control registerRangeFrom: 2 length: 1.
	done := self newFlag.
	transaction := self start: [ | published |
		published := Transaction atomic: [ | k |
			storage awaitAt: 1 put: 1.
			ConformanceProgressTest note: #attempt.
			k := ConformanceProgressTest passesOf: #attempt.
			ConformanceProgressTest awaitChange: k.
			k ].
		done at: 1 put: 1.
		published ].
	ConformanceProgressTest disturb: done with: [ :k |
		TaskScope run: [ :scope |
			scope fork: [ nil ] under: (BorrowRequest perform: aSelector with: other) ] ].
	self assert: 1 equals: (storage at: 1).
	^ transaction observation value
]

{ #category : #tests }
ConformanceProgressTest >> testALoanOfAnotherSlotIsHeldBack [
	"§16.8.2, §4.14.1: a loan of one slot costs a transaction that has written another slot of the storage
	an attempt, since the runtime notes for the storage as a whole when it was lent. Whoever lends the
	other slot in every attempt waits in the end, and the transaction publishes."
	self assert: (self publishesBesideLoansOfAnotherSlot: #exclusive:) >= 18
]

{ #category : #tests }
ConformanceProgressTest >> testAReadOnlyLoanOfAnotherSlotIsHeldBack [
	"The same for a loan that lets everybody read."
	self assert: (self publishesBesideLoansOfAnotherSlot: #readOnly:) >= 18
]

{ #category : #tasks }
ConformanceProgressTest class >> lendOnTwice: aFootprint beside: anotherFootprint inOrder: isInOrder awaiting: aBoolean [
	"Inside a transaction: lend both footprints to one member, which lends aFootprint on two times, to
	two members one after the other, or to the first of two that anotherFootprint is lent to the
	second of. If aBoolean, the members of the first of these lendings go on until a process named
	'writer' waits for the storage."
	#(1)
		parallelDo: [ :each |
			#(true false) do: [ :isFirst |
				#(1 2)
					parallelDo: [ :i |
						(isFirst and: [ aBoolean ]) ifTrue: [
							TransactionPrecedenceWaitTest until: 'writer' waitsOn: #access ] ]
					under: (isInOrder
						ifTrue: [ BorrowRequest sequential: aFootprint ]
						ifFalse: [ BorrowRequest exclusiveEach: { aFootprint. anotherFootprint } ]) ] ]
		under: (self lendingOn: aFootprint) , (self lendingOn: anotherFootprint)
]

{ #category : #tasks }
ConformanceProgressTest class >> lendingOn: aFootprint [
	"The plan that lends aFootprint to one member, which may lend it on."
	^ BorrowRequest mode: #exclusive footprint: { aFootprint } delegation: #partition assignment: #each
]

{ #category : #rounds }
ConformanceProgressTest >> publishesLendingOnTwiceInOrder: isInOrder [
	"Three processes write the three cells of a storage without a pause, while a transaction lends it
	to a member that lends it on two times. In each of the first 16 attempts one of the writes waits
	when the first of these lendings ends. As a rule it goes before the second, which costs the
	attempt (ADR-020 I.5). The transaction accesses none of the cells and waits for nobody, so
	nothing of §16.8.1 has happened to it. It passes the writes in attempt 17, which is published;
	then they go on."
	| control storage whole other done writers published |
	control := SharedStorage managedSize: 3 initial: 0.
	storage := control readWrite.
	whole := control footprint.
	other := (SharedStorage managedSize: 1 initial: 0) footprint.
	done := self newFlag.
	writers := (1 to: 3) collect: [ :cell |
		self start: [
			Processor activeProcess name: 'writer'.
			ConformanceProgressTest writeNeighbour: storage from: cell until: done atMost: SmallInteger maxVal ] ].
	ConformanceProgressTest waitForWritesTo: storage.
	Processor activeProcess name: 'lender'.
	published := Transaction atomic: [ | discards |
		discards := ConformanceProgressTest discards.
		ConformanceProgressTest
			lendOnTwice: whole
			beside: other
			inOrder: isInOrder
			awaiting: discards < 16.
		discards + 1 ].
	done at: 1 put: 1.
	writers do: [ :each | self assert: each observation value ].
	self assert: 17 equals: published
]

{ #category : #waiting }
ConformanceProgressTest class >> waitForWritesTo: aStorage [
	"Yield until each cell of aStorage has been written."
	[ (1 to: 3) allSatisfy: [ :cell | (aStorage at: cell) ~= 0 ] ] whileFalse: [ Processor yield ]
]

{ #category : #tests }
ConformanceProgressTest >> testATransactionThatLendsOnTwiceInOrderPublishesBesideWriters [
	"§16.8.2, §4.16.6: the writers are held back in the end, and the transaction publishes."
	self publishesLendingOnTwiceInOrder: true
]

{ #category : #tests }
ConformanceProgressTest >> testATransactionThatLendsOnTwicePublishesBesideWriters [
	"As above, without a lending in input order."
	self publishesLendingOnTwiceInOrder: false
]

{ #category : #tests }
ConformanceProgressTest >> testATransactionWithManyCausesRunsAlone [
	"§16.8.2. Holding back what has discarded the transaction does not help it here, so it runs alone
	in the end: it yields 20 times, and the process that waits for its note passes no checkpoint."
	| bytes own done disturber other seen published |
	bytes := self sharedBytes: 8 * 48.
	own := self newFlag.
	done := self newFlag.
	seen := self newFlag.
	disturber := self start: [ ConformanceProgressTest scatterOver: bytes until: done ].
	other := self start: [
		ConformanceProgressTest after: #alone write: own note: #otherRan ].
	published := ConformanceProgressTest increment: bytes whenAlone: [
		ConformanceProgressTest note: #alone.
		20 timesRepeat: [ Processor yield ].
		seen at: 1 put: (ConformanceProgressTest passesOf: #otherRan) + 1 ].
	done at: 1 put: 1.
	self assert: 33 equals: published.
	self assert: 1 equals: (seen at: 1).
	self assert: 1 equals: (bytes at: 1).
	self assert: #otherRan equals: other observation value.
	self assert: disturber observation value >= 32
]

{ #category : #tests }
ConformanceProgressTest >> testAnEndlessBodyThatHoldsOthersBackDoesNotStopThem [
	"§27.2; §16.8.4: 'completion of a body that is not finite' is not promised. One attempt goes on
	until the process that it holds back has written: the pause ends after its steps, and the write is
	performed."
	| bytes done disturber published |
	bytes := self sharedBytes: 8.
	done := self newFlag.
	disturber := self start: [
		ConformanceProgressTest disturb: done with: [ :k | bytes at: 2 put: k ] ].
	published := ConformanceProgressTest increment: bytes whenHeldBack: [ :k |
		(ConformanceProgressTest passesOf: #endless) = 0 ifTrue: [
			ConformanceProgressTest note: #endless.
			[ (ConformanceProgressTest passesOf: #disturbed) >= k ]
				whileFalse: [ Processor yield ] ] ].
	done at: 1 put: 1.
	self assert: published > 18.
	self assert: 1 equals: (self arrivalsAt: #endless).
	self assert: 1 equals: (bytes at: 1).
	self assert: disturber observation value >= 18
]

{ #category : #tests }
ConformanceProgressTest >> testAnEndlessBodyThatRunsAloneDoesNotStopTheOthers [
	"§27.2. The attempt that runs alone goes on until a process outside has passed its checkpoint: the
	pause ends after its steps, and every other process runs again."
	| bytes own done disturber other published |
	bytes := self sharedBytes: 8 * 48.
	own := self newFlag.
	done := self newFlag.
	disturber := self start: [ ConformanceProgressTest scatterOver: bytes until: done ].
	other := self start: [
		ConformanceProgressTest after: #alone write: own note: #otherRan ].
	published := ConformanceProgressTest increment: bytes whenAlone: [
		ConformanceProgressTest note: #alone.
		20 timesRepeat: [ Processor yield ].
		(ConformanceProgressTest passesOf: #otherRan) = 0
			ifTrue: [ ConformanceProgressTest note: #undisturbed ].
		ConformanceProgressTest waitForPass: #otherRan ].
	done at: 1 put: 1.
	self assert: (self arrivalsAt: #undisturbed) > 0.
	self assert: published >= 33.
	self assert: 1 equals: (bytes at: 1).
	self assert: #otherRan equals: other observation value.
	self assert: disturber observation value >= 32
]

{ #category : #tests }
ConformanceProgressTest >> testATransactionWaitsForABorrowOfAProcessItHoldsBack [
	"§4.14.2, §16.8.2: the process that is held back holds an exclusive borrow, for which the
	transaction then waits. The pause ends as it does, the write is performed, the borrow returns and
	the transaction completes."
	| control lent bytes transaction |
	control := SharedStorage managedSize: 1 initial: #new.
	lent := control readWrite.
	bytes := self sharedBytes: 8.
	transaction := self start: [
		Transaction atomic: [ | old k |
			old := bytes at: 1.
			ConformanceProgressTest note: #attempt.
			k := ConformanceProgressTest passesOf: #attempt.
			((ConformanceProgressTest passesOf: #waits) > 0
				or: [ ConformanceProgressTest awaitChange: k ]) ifTrue: [
					ConformanceProgressTest note: #waits.
					lent awaitAt: 1 put: #transaction ].
			bytes at: 1 put: old + 1.
			k ] ].
	TaskScope run: [ :scope |
		scope
			fork: [ | var changes |
				Processor activeProcess name: 'disturber'.
				changes := 0.
				[ (ConformanceProgressTest passesOf: #waits) = 0 ] whileTrue: [
					(ConformanceProgressTest passesOf: #attempt) > changes
						ifTrue: [
							changes := changes + 1.
							bytes at: 2 put: changes.
							ConformanceProgressTest note: #disturbed ]
						ifFalse: [ Processor yield ] ].
				lent at: 1 put: #borrower ]
			under: (BorrowRequest exclusive: control footprint) ].
	self assert: transaction observation value > 18.
	self assert: 1 equals: (bytes at: 1).
	self assert: (self arrivalsAt: #disturbed) equals: (bytes at: 2).
	self assert: #transaction equals: (lent at: 1)
]

{ #category : #tests }
ConformanceProgressTest >> testClosedChildrenCompleteWhileOthersAreHeldBack [
	"§16.8.2, §20.1: a transaction with 40 closed children, more than there are workers, completes
	while it holds the disturber back."
	| bytes counts done disturber published |
	bytes := self sharedBytes: 8.
	counts := SharedStorage size: 40 initial: 0.
	done := self newFlag.
	disturber := self start: [
		ConformanceProgressTest disturb: done with: [ :k | bytes at: 2 put: k ] ].
	published := ConformanceProgressTest increment: bytes whenHeldBack: [ :k |
		(1 to: 40) asArray parallelDo: [ :i | counts at: i put: (counts at: i) + i ] ].
	done at: 1 put: 1.
	self assert: published >= 18.
	self assert: 1 equals: (bytes at: 1).
	self assert: (1 to: 40) asArray equals: ((1 to: 40) collect: [ :i | counts at: i ]) asArray.
	self assert: disturber observation value equals: (bytes at: 2)
]

{ #category : #tests }
ConformanceProgressTest >> testClosedChildrenCompleteWhileTheTransactionRunsAlone [
	"§16.8.2, §20.1: the children of a transaction that runs alone run, and nobody else does: the
	disturber, which is ready all the time, makes no change after its 32nd."
	| bytes counts done seen disturber published |
	bytes := self sharedBytes: 8 * 48.
	counts := SharedStorage size: 40 initial: 0.
	done := self newFlag.
	seen := self newFlag.
	disturber := self start: [ ConformanceProgressTest scatterOver: bytes until: done ].
	published := ConformanceProgressTest increment: bytes whenAlone: [
		(1 to: 40) asArray parallelDo: [ :i | counts at: i put: (counts at: i) + i ].
		seen at: 1 put: (ConformanceProgressTest passesOf: #disturbed) ].
	done at: 1 put: 1.
	self assert: 33 equals: published.
	self assert: 32 equals: (seen at: 1).
	self assert: 1 equals: (bytes at: 1).
	self assert: (1 to: 40) asArray equals: ((1 to: 40) collect: [ :i | counts at: i ]) asArray.
	self assert: disturber observation value >= 32
]

{ #category : #tests }
ConformanceProgressTest >> testABodyLongerThanTheFirstPauseCompletes [
	"§16.8.2: a pause ends after 65536 steps at first, and each further discard doubles that. A body
	of more than four times as many, whose neighbour is written whenever its writer can run,
	completes."
	| bytes done disturber published |
	bytes := self sharedBytes: 8.
	done := self newFlag.
	disturber := self start: [
		ConformanceProgressTest writeNeighbour: bytes from: 2 until: done atMost: SmallInteger maxVal ].
	published := Transaction atomic: [ | old |
		ConformanceProgressTest note: #attempt.
		old := bytes at: 1.
		ConformanceProgressTest work: 90000.
		Processor yield.
		bytes at: 1 put: old + 1.
		ConformanceProgressTest passesOf: #attempt ].
	done at: 1 put: 1.
	self assert: 1 equals: (bytes at: 1).
	self assert: published <= 40.
	self assert: disturber observation value
]

{ #category : #tests }
ConformanceProgressTest >> testAProcessThatIsHeldBackCanBeCancelled [
	"§8.4, §16.8.2: the wait is a cancellation point. The disturber is cancelled while it is held back,
	and the transaction goes on. Its attempts are counted as the runtime counts them: one may be discarded
	before it notes anything."
	| bytes done disturber transaction |
	bytes := self sharedBytes: 8.
	done := self newFlag.
	disturber := self start: [
		[ ConformanceProgressTest disturb: done with: [ :k | bytes at: 2 put: k ] ]
			ifCurtailed: [ ConformanceProgressTest note: #curtailed ] ].
	transaction := self start: [
		Transaction atomic: [ | old k |
			old := bytes at: 1.
			ConformanceProgressTest note: #attempt.
			k := ConformanceProgressTest passesOf: #attempt.
			((ConformanceProgressTest passesOf: #curtailed) = 0
				and: [ ConformanceProgressTest awaitChange: k ]) ifTrue: [
					ConformanceProgressTest note: #heldBack.
					ConformanceProgressTest waitForPass: #curtailed ].
			bytes at: 1 put: old + 1.
			ConformanceProgressTest discards + 1 ] ].
	ConformanceProgressTest waitForPass: #heldBack.
	disturber cancel.
	self assert: transaction observation value >= 18.
	self assert: 1 equals: (bytes at: 1).
	self assert: disturber awaitOutcome isCancelled
]

{ #category : #tests }
ConformanceProgressTest >> testTwoTransactionsHaveThePauseOneAfterTheOther [
	"§16.8.2: one transaction at a time holds others back. Two transactions on the neighbouring bytes 1
	and 3 are both discarded by the writer of byte 2, 16 times and more; each publishes, whichever has
	the pause first."
	| bytes done first second disturber |
	bytes := self sharedBytes: 8.
	done := self newFlag.
	disturber := self start: [
		ConformanceProgressTest writeNeighbour: bytes from: 2 until: done atMost: SmallInteger maxVal ].
	first := self start: [ ConformanceProgressTest addTen: bytes at: 1 ].
	second := self start: [ ConformanceProgressTest addTen: bytes at: 3 ].
	self assert: #added equals: first observation value.
	self assert: #added equals: second observation value.
	done at: 1 put: 1.
	self assert: 10 equals: (bytes at: 1).
	self assert: 10 equals: (bytes at: 3).
	self assert: disturber observation value
]
