"For whom a lending in input order inside a transaction waits before it grants the footprint to its
next member (spec §4.16.4, §4.16.6; ADR-020 I.5 and its amendment on whom a regrant waits for). An
execution outside the transaction that waits for the footprint, a stranger here, is let through
first when it can go on once the predecessor's grant has returned. It is passed by while a
transaction-local grant keeps it waiting, whoever's it is: a grant that encloses the operation
returns only after the last member, and another transaction may itself wait, through its own next
member, for a stranger that this transaction keeps waiting. A stranger that was passed by keeps its
registration, and the next member waits for it as soon as nothing keeps it waiting any more.

The strangers are tasks with names. The members wait until RuntimeDiagnostics shows a stranger
parked on its access, so that no order depends on time. Every test shows that it is about what it
says: each member checks that a transaction-local grant stands and notes which strangers it sees
parked (#strangerWaits1 for the first member), and the tests assert these notes. A process that fails
notes #failed, and whoever waits for it fails at once."
Class {
	#name : #SequentialRegrantTest,
	#superclass : #TestCase,
	#instVars : [ 'tasks' ],
	#category : 'Kernel-Tests'
}

{ #category : #waiting }
SequentialRegrantTest class >> note: aSymbol [
	"Arrive at the checkpoint aSymbol."
	Checkpoint reach: aSymbol
]

{ #category : #waiting }
SequentialRegrantTest class >> party: aBlock [
	"Evaluate aBlock, what one process of a test does, and note its failure: nobody waits for it then."
	^ aBlock on: Error do: [ :e |
		self note: #failed.
		e pass ]
]

{ #category : #waiting }
SequentialRegrantTest class >> waitUntil: aBlock [
	"Yield until aBlock answers true. Fail as soon as a process of the test has failed."
	[ aBlock value ] whileFalse: [
		(self isNoted: #failed) ifTrue: [ self error: 'another process of this test has failed' ].
		Processor yield ]
]

{ #category : #waiting }
SequentialRegrantTest class >> isNoted: aSymbol [
	^ RuntimeDiagnostics checkpointTrace includes: aSymbol
]

{ #category : #waiting }
SequentialRegrantTest class >> awaitNote: aSymbol [
	"Yield until the checkpoint aSymbol has been passed."
	self waitUntil: [ self isNoted: aSymbol ]
]

{ #category : #waiting }
SequentialRegrantTest class >> isWaiting: aString [
	"Whether a live process named aString is parked on an access."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == #access ] ] ]
]

{ #category : #waiting }
SequentialRegrantTest class >> member: anInteger sees: names [
	"What every member does while it holds its grant: check that there is one, and yield until each
	process of names is parked on an access, noting that, #strangerWaits1 for the first member and the
	process 'stranger', or has noted the end of it. Such a process stays parked while the grant stands."
	(RuntimeDiagnostics leases anySatisfy: [ :row | (row at: 2) == #transactionLocal ])
		ifFalse: [ self error: 'no grant of a transaction stands' ].
	names do: [ :name | | seen done |
		seen := (name , 'Waits' , anInteger printString) asSymbol.
		done := (name , 'Done') asSymbol.
		self waitUntil: [ | waits |
			waits := self isWaiting: name.
			waits ifTrue: [ self note: seen ].
			waits or: [ self isNoted: done ] ] ]
]

{ #category : #tasks }
SequentialRegrantTest class >> stranger: aString after: aSymbol do: aBlock [
	"A process named aString: evaluate aBlock once aSymbol has been passed, and note its end. The
	note before aBlock keeps broader Level 0 from beginning the access while aSymbol is still awaited."
	Processor activeProcess name: aString.
	self party: [
		self awaitNote: aSymbol.
		self note: (aString , 'Begins') asSymbol.
		aBlock value.
		self note: (aString , 'Done') asSymbol ].
	^ #ok
]

{ #category : #tasks }
SequentialRegrantTest class >> writing: anArray upTo: anInteger inTheCleanupAfter: aSymbol [
	"The process 'stranger': it yields until it is cancelled, and in the cleanup block writes the
	Integers up to anInteger into anArray, one after the other, once aSymbol has been passed."
	Processor activeProcess name: 'stranger'.
	[ self note: #idle. [ true ] whileTrue: [ Processor yield ] ] ensure: [
		self awaitNote: aSymbol.
		self note: #strangerBegins.
		1 to: anInteger do: [ :k | anArray at: 1 put: k ].
		self note: #strangerDone ]
]

{ #category : #lending }
SequentialRegrantTest class >> readInOrder: anInteger from: anArray under: aRequest [
	"In a transaction: three members, one after the other, each read cell 1 of anArray and note what
	they read. Each keeps its grant until the stranger waits to write the next Integer, unless that has
	written anInteger, its last one. A write between two members makes the transaction run again, so in
	the end all three read anInteger; the notes of the earlier runs stay."
	^ Transaction atomic: [
		#(1 2 3)
			parallelCollect: [ :i | | value |
				value := anArray at: 1.
				SequentialRegrantTest note: (#read , value printString) asSymbol; note: #one.
				value = anInteger ifFalse: [ SequentialRegrantTest member: i sees: #('stranger') ].
				value ]
			under: aRequest ]
]

{ #category : #lending }
SequentialRegrantTest class >> lend: aFootprint mode: aMode delegation: aDelegation for: names [
	"Inside a transaction: lend aFootprint as aMode to one member, which lends it on in input order."
	^ #(1)
		parallelCollect: [ :each | SequentialRegrantTest lendInOrder: aFootprint mode: aMode for: names ]
		under: (BorrowRequest mode: aMode footprint: { aFootprint } delegation: aDelegation assignment: #each)
]

{ #category : #lending }
SequentialRegrantTest class >> lendInOrder: aFootprint mode: aMode for: names [
	"Inside a transaction: lend aFootprint as aMode to two members, one after the other. Each keeps it
	until each process of names waits."
	^ #(1 2)
		parallelCollect: [ :i | SequentialRegrantTest member: i holdingFor: names ]
		under: (BorrowRequest mode: aMode footprint: aFootprint delegation: #none assignment: #sequential)
]

{ #category : #lending }
SequentialRegrantTest class >> member: anInteger holdingFor: names [
	"What a member does that only keeps its grant until each process of names waits, or has finished.
	It notes #one, #two or #three before."
	self note: (#(one two three) at: anInteger).
	self member: anInteger sees: names.
	^ anInteger
]

{ #category : #running }
SequentialRegrantTest >> start: aBlock [
	"A task that evaluates aBlock, cancelled at the end of the test. A cancellation of the test waits
	while the task is started and noted (§8.4), so that it leaves none behind."
	| var task |
	[ ] ensure: [
		task := Task execute: aBlock.
		tasks := (tasks ifNil: [ #() ]) copyWith: task ].
	^ task
]

{ #category : #running }
SequentialRegrantTest >> tearDown [
	(tasks ifNil: [ #() ]) do: [ :each | each cancel ]
]

{ #category : #notes }
SequentialRegrantTest >> trace [
	^ RuntimeDiagnostics checkpointTrace
]

{ #category : #notes }
SequentialRegrantTest >> assert: aSymbol notedBefore: anotherSymbol [
	"Assert that both checkpoints were passed, aSymbol first."
	| trace first second |
	trace := self trace.
	first := trace indexOf: aSymbol.
	second := trace indexOf: anotherSymbol.
	self assert: first > 0.
	self assert: second > 0.
	self assert: first < second
]

{ #category : #notes }
SequentialRegrantTest >> assertPassedBy: aString [
	"Assert that both members were lent the footprint while the process named aString was parked on its
	access, which it ended after the second one had begun."
	self assert: #one notedBefore: (aString , 'Waits1') asSymbol.
	self assert: (aString , 'Waits1') asSymbol notedBefore: #two.
	self assert: #two notedBefore: (aString , 'Waits2') asSymbol.
	self assert: (aString , 'Waits2') asSymbol notedBefore: (aString , 'Done') asSymbol.
	self assert: 1 equals: (self arrivalsAt: #two).
	self assert: 0 equals: (self arrivalsAt: #familyDoomed)
]

{ #category : #notes }
SequentialRegrantTest >> arrivalsAt: aSymbol [
	^ self trace count: [ :each | each == aSymbol ]
]

{ #category : #fixtures }
SequentialRegrantTest >> pass: aReference footprint: whole by: aSelector under: aMode delegation: aDelegation [
	"A stranger waits to write cell 1 of aReference with aSelector while the first of two members
	holds whole, which their transaction has lent as aMode to the member that lends it on to them. The
	second member is granted whole although the stranger waits, and the stranger writes once the
	enclosing grant has returned."
	| stranger answer |
	stranger := self start: [
		SequentialRegrantTest
			stranger: 'stranger'
			after: #one
			do: [ aReference perform: aSelector with: 1 with: #stranger ] ].
	answer := SequentialRegrantTest party: [
		Transaction atomic: [
			SequentialRegrantTest lend: whole mode: aMode delegation: aDelegation for: #('stranger') ] ].
	self assert: { #(1 2) asArray } equals: answer.
	self assert: #ok equals: stranger value.
	self assertPassedBy: 'stranger'.
	self assert: #stranger equals: (aReference at: 1)
]

{ #category : #fixtures }
SequentialRegrantTest >> passInAStorageBy: aSelector under: aMode delegation: aDelegation [
	| control |
	control := SharedStorage managedSize: 1 initial: 0.
	self pass: control readWrite footprint: control footprint by: aSelector under: aMode delegation: aDelegation
]

{ #category : #'tests - an enclosing grant' }
SequentialRegrantTest >> testAWriterPassedByUnderAnExclusiveGrant [
	"§4.16.4, §4.16.6; ADR-020 I.5: at:put: waits for the enclosing exclusive grant, which returns
	after the last member. The second member does not wait for it: they would wait for each other for
	ever."
	self passInAStorageBy: #at:put: under: #exclusive delegation: #partition
]

{ #category : #'tests - an enclosing grant' }
SequentialRegrantTest >> testAWriterPassedByUnderAReadOnlyGrant [
	"As above, both grants read-only."
	self passInAStorageBy: #at:put: under: #readOnly delegation: #readOnly
]

{ #category : #'tests - an enclosing grant' }
SequentialRegrantTest >> testAWaitingFormPassedByUnderAnExclusiveGrant [
	"As above, the stranger writing with awaitAt:put:."
	self passInAStorageBy: #awaitAt:put: under: #exclusive delegation: #partition
]

{ #category : #'tests - an enclosing grant' }
SequentialRegrantTest >> testAWaitingFormPassedByUnderAReadOnlyGrant [
	"As above, the stranger writing with awaitAt:put:, both grants read-only."
	self passInAStorageBy: #awaitAt:put: under: #readOnly delegation: #readOnly
]

{ #category : #fixtures }
SequentialRegrantTest >> passInARegionUnder: aPlan by: aBlock [
	"As pass:footprint:by:under:delegation: for objects of a shared region: aPlan lends one
	footprint for the whole operation and one in input order, and the access of aBlock, the
	stranger's, waits for the grants of both."
	| stranger answer |
	stranger := self start: aBlock.
	answer := SequentialRegrantTest party: [
		Transaction atomic: [
			#(1 2)
				parallelCollect: [ :i | SequentialRegrantTest member: i holdingFor: #('stranger') ]
				under: aPlan ] ].
	self assert: #(1 2) asArray equals: answer.
	self assert: #ok equals: stranger value.
	self assertPassedBy: 'stranger'
]

{ #category : #'tests - an enclosing grant' }
SequentialRegrantTest >> testAWriterInASharedRegionPassedBy [
	"As above for an Array of a shared region, whose accesses wait in the queue of the grant they
	met (ADR-019 F.3) and not in a storage's. One plan lends it read-only for the whole operation and
	read-only in input order."
	| region array whole |
	region := SharedRegion create.
	array := region allocateDuring: [ Array with: 0 ].
	whole := region registerSubregionContaining: { array }.
	self
		passInARegionUnder: (BorrowRequest readOnly: whole)
			, (BorrowRequest mode: #readOnly footprint: whole delegation: #none assignment: #sequential)
		by: [ SequentialRegrantTest stranger: 'stranger' after: #one do: [ array at: 1 put: #stranger ] ].
	self assert: #stranger equals: (array at: 1)
]

{ #category : #'tests - an enclosing grant' }
SequentialRegrantTest >> testAnAppendPassedByThatNeedsTwoObjects [
	"As above, the stranger's append writing two objects: the builder, lent in input order, and its
	buffer, lent read-only for the whole operation. It waits for the builder first. When that has
	returned it looks again and waits for the buffer: a second member that began to wait for it in
	between asks again."
	| region buffer builder |
	region := SharedRegion create.
	buffer := region allocateDuring: [ ByteBuffer new: 64 ].
	builder := region allocateDuring: [ SequentialRegrantTest builderWriting: buffer ].
	self
		passInARegionUnder: (BorrowRequest readOnly: (region registerSubregionContaining: { buffer }))
			, (BorrowRequest sequential: (region registerSubregionContaining: { builder }))
		by: [ SequentialRegrantTest stranger: 'stranger' after: #one do: [ builder nextPutAll: 'x' ] ].
	self assert: 1 equals: builder size
]

{ #category : #'tests - an enclosing grant' }
SequentialRegrantTest >> testAWriterPassedByInANestedTransaction [
	"As above, three grants deep: inside an atomicNested: the member that was lent the storage lends
	it on to a member of a collection of its own, and that one lends it on in input order. All of them
	are one transaction, whose grants the stranger waits for."
	| control shared whole stranger answer |
	control := SharedStorage managedSize: 1 initial: 0.
	shared := control readWrite.
	whole := control footprint.
	stranger := self start: [
		SequentialRegrantTest
			stranger: 'stranger'
			after: #one
			do: [ shared at: 1 put: #stranger ] ].
	answer := SequentialRegrantTest party: [
		Transaction atomic: [
			#(1)
				parallelCollect: [ :each |
					Transaction atomicNested: [
						SequentialRegrantTest lend: whole mode: #exclusive delegation: #partition for: #('stranger') ] ]
				under: (BorrowRequest mode: #exclusive footprint: { whole } delegation: #partition assignment: #each) ] ].
	self assert: { { #(1 2) asArray } } equals: answer.
	self assert: #ok equals: stranger value.
	self assertPassedBy: 'stranger'.
	self assert: #stranger equals: (shared at: 1)
]

{ #category : #fixtures }
SequentialRegrantTest >> letThroughBy: aSelector [
	"A stranger waits to write with aSelector for the first member's grant alone, while the
	transaction holds another storage for the whole operation. Answer what the second member reads."
	| control shared whole other kept stranger answer |
	control := SharedStorage managedSize: 1 initial: 0.
	shared := control readWrite.
	whole := control footprint.
	other := SharedStorage managedSize: 1 initial: 0.
	kept := other footprint.
	stranger := self start: [
		SequentialRegrantTest
			stranger: 'stranger'
			after: #one
			do: [ shared perform: aSelector with: 1 with: #stranger ] ].
	answer := SequentialRegrantTest party: [
		Transaction atomic: [
			#(1 2)
				parallelCollect: [ :i |
					i = 1
						ifTrue: [ SequentialRegrantTest member: i holdingFor: #('stranger') ]
						ifFalse: [
							SequentialRegrantTest member: i holdingFor: #().
							SequentialRegrantTest note: ('read ' , (shared at: 1) printString) asSymbol.
							shared at: 1 ] ]
				under: (BorrowRequest readOnly: kept) , (BorrowRequest sequential: whole) ] ].
	self assert: #ok equals: stranger value.
	self assert: #one notedBefore: #strangerWaits1.
	self assert: #strangerWaits1 notedBefore: #two.
	self assert: 0 equals: (self arrivalsAt: #'read 0').
	self assert: 0 equals: (self arrivalsAt: #familyDoomed).
	^ answer at: 2
]

{ #category : #'tests - a stranger that can go on' }
SequentialRegrantTest >> testAWriterThatCanGoOnIsLetThrough [
	"ADR-020 I.5: once the first member's grant has returned nothing keeps the stranger waiting, so
	the second member waits for it and reads what it wrote, whatever else its transaction holds."
	self assert: #stranger equals: (self letThroughBy: #at:put:)
]

{ #category : #'tests - a stranger that can go on' }
SequentialRegrantTest >> testAWaitingFormThatCanGoOnIsLetThrough [
	"As above, the stranger writing with awaitAt:put:."
	self assert: #stranger equals: (self letThroughBy: #awaitAt:put:)
]

{ #category : #tasks }
SequentialRegrantTest class >> olderWriting: aReference [
	"A transaction in a process named 'other' that is older than the lending one: it begins before
	the lending, writes once the first member holds the storage, and waits at its retry point."
	| outcome |
	Processor activeProcess name: 'other'.
	outcome := self party: [
		Transaction atomic: [
			self note: #otherBegan; awaitNote: #one.
			aReference at: 1 put: #other.
			#committed ] ].
	self note: #otherDone.
	^ outcome
]

{ #category : #tasks }
SequentialRegrantTest class >> youngerWriting: aReference [
	"As olderWriting:, begun once the first member holds the storage."
	| outcome |
	Processor activeProcess name: 'other'.
	outcome := self party: [
		self awaitNote: #one.
		Transaction atomic: [
			aReference at: 1 put: #other.
			#committed ] ].
	self note: #otherDone.
	^ outcome
]

{ #category : #fixtures }
SequentialRegrantTest >> besideTransaction: isOlder [
	"Another transaction waits at its retry point to write the storage that a member of the lending
	one was lent and lends on in input order."
	| control shared whole other answer |
	control := SharedStorage managedSize: 1 initial: 0.
	shared := control readWrite.
	whole := control footprint.
	other := self start: [
		isOlder
			ifTrue: [ SequentialRegrantTest olderWriting: shared ]
			ifFalse: [ SequentialRegrantTest youngerWriting: shared ] ].
	isOlder ifTrue: [ SequentialRegrantTest awaitNote: #otherBegan ].
	answer := SequentialRegrantTest party: [
		Transaction atomic: [
			SequentialRegrantTest lend: whole mode: #exclusive delegation: #partition for: #('other') ] ].
	self assert: { #(1 2) asArray } equals: answer.
	self assert: #committed equals: other value.
	self assert: #one notedBefore: #otherWaits1.
	self assert: #other equals: (shared at: 1)
]

{ #category : #'tests - another transaction' }
SequentialRegrantTest >> testAnOlderTransactionUnderAnEnclosingGrantDoomsTheLending [
	"ADR-020 I.5: an older transaction waits at its retry point for the enclosing grant. The second
	member does not wait for it: its transaction is doomed and returns every grant, the enclosing one
	too, so the older one goes on and commits, and the lending runs again after it."
	self besideTransaction: true.
	self assert: (self arrivalsAt: #familyDoomed) > 0.
	self assert: #otherWaits1 notedBefore: #familyDoomed.
	self assert: #otherDone notedBefore: #two
]

{ #category : #'tests - another transaction' }
SequentialRegrantTest >> testAYoungerTransactionUnderAnEnclosingGrantIsPassedBy [
	"ADR-020 I.5: a younger transaction's registration holds no regrant back. It commits after the
	lending."
	self besideTransaction: false.
	self assertPassedBy: 'other'
]

{ #category : #lending }
SequentialRegrantTest class >> builderWriting: aBuffer [
	"A StringBuilder that writes into aBuffer, an object of another region: one nextPutAll: writes
	both."
	| builder |
	builder := StringBuilder new.
	builder instVarAt: 1 put: aBuffer.
	^ builder
]

{ #category : #lending }
SequentialRegrantTest class >> regionAt: index in: exchange [
	"The part that a transaction's process prepares: a shared region with a buffer, put into exchange
	at index, and a builder that writes the other process's buffer, put there at index + 2. Answer
	the footprints of the buffer and the builder, and the builder."
	| region buffer builder |
	region := SharedRegion create.
	buffer := region allocateDuring: [ ByteBuffer new: 64 ].
	exchange at: index put: buffer.
	self waitUntil: [ (exchange at: 3 - index) notNil ].
	builder := region allocateDuring: [ self builderWriting: (exchange at: 3 - index) ].
	exchange at: index + 2 put: builder.
	^ {
		region registerSubregionContaining: { buffer }.
		region registerSubregionContaining: { builder }.
		builder }
]

{ #category : #lending }
SequentialRegrantTest class >> transactionAt: index in: exchange for: names [
	"The process of one of two transactions: it lends its buffer read-only to both members and its
	builder to one after the other. The first member keeps the builder until the other transaction's
	first member has its own and each process of names waits. Answer the number of its members."
	| answer |
	answer := self party: [ | parts buffer builder here there |
		parts := self regionAt: index in: exchange.
		buffer := parts at: 1.
		builder := parts at: 2.
		here := #(lentA lentB) at: index.
		there := #(lentA lentB) at: 3 - index.
		Transaction atomic: [
			#(1 2)
				parallelCollect: [ :i |
					i = 1 ifTrue: [ SequentialRegrantTest note: here; awaitNote: there ].
					SequentialRegrantTest member: i sees: names.
					i ]
				under: (BorrowRequest readOnly: buffer) , (BorrowRequest sequential: builder) ] ].
	^ answer size
]

{ #category : #tasks }
SequentialRegrantTest class >> stranger: aString appendingAt: index in: exchange [
	"Append with the builder at index in exchange, once both transactions have lent theirs."
	^ self
		stranger: aString
		after: #lentA
		do: [
			self awaitNote: #lentB.
			(exchange at: index) nextPutAll: 'x' ]
]

{ #category : #fixtures }
SequentialRegrantTest >> twoTransactionsWithStrangers: names [
	"Two transactions, each lending in input order the builder that writes the buffer which the other
	one lends read-only for its whole operation, and up to two strangers, one appending with each
	builder. Every one of them comes to its end."
	| exchange one other strangers |
	exchange := SharedStorage size: 4 initial: nil.
	one := self start: [ SequentialRegrantTest transactionAt: 1 in: exchange for: names ].
	other := self start: [ SequentialRegrantTest transactionAt: 2 in: exchange for: names ].
	strangers := names collectWithIndex: [ :name :index |
		self start: [ SequentialRegrantTest stranger: name appendingAt: index + 2 in: exchange ] ].
	self assert: 2 equals: one value.
	self assert: 2 equals: other value.
	strangers do: [ :each | self assert: #ok equals: each value ].
	self assert: (self arrivalsAt: #lentA) > 0.
	self assert: (self arrivalsAt: #lentB) > 0.
	names doWithIndex: [ :name :index |
		self assert: 1 equals: (exchange at: index + 2) size.
		self assert: (name , 'Waits1') asSymbol notedBefore: (name , 'Done') asSymbol.
		self assert: (name , 'Waits2') asSymbol notedBefore: (name , 'Done') asSymbol ]
]

{ #category : #'tests - two transactions' }
SequentialRegrantTest >> testTwoTransactionsWithoutAStranger [
	"The two lendings of the tests below, with nobody who waits."
	self twoTransactionsWithStrangers: #()
]

{ #category : #'tests - two transactions' }
SequentialRegrantTest >> testTwoTransactionsAndOneStranger [
	"The stranger's append waits for the first transaction's builder and then for the other one's
	buffer, which the other transaction keeps for its whole operation."
	self twoTransactionsWithStrangers: #('strangerA')
]

{ #category : #'tests - two transactions' }
SequentialRegrantTest >> testTwoTransactionsAndTwoStrangers [
	"ADR-020 I.5: each stranger, having waited for a builder, waits for the buffer that the other
	transaction keeps for its whole operation. If a second member waited for the stranger of its
	builder, the four would wait in a circle: the first transaction for one stranger, that one for the
	second transaction, which would wait for the other stranger, and that one for the first
	transaction. So it matters whether a stranger can go on, and not whose grant keeps it waiting."
	self twoTransactionsWithStrangers: #('strangerA' 'strangerB')
]

{ #category : #tasks }
SequentialRegrantTest class >> keeping: index in: exchange until: aSymbol [
	"The process of the transaction that keeps the buffer the stranger needs, lent read-only to a
	member, until aSymbol has been passed, or for #lenderWaits until the process named 'lender' waits."
	self party: [ | buffer |
		buffer := (self regionAt: index in: exchange) at: 1.
		Transaction atomic: [
			#(1)
				parallelDo: [ :i |
					SequentialRegrantTest note: #kept.
					aSymbol == #lenderWaits
						ifTrue: [ SequentialRegrantTest member: i sees: #('lender') ]
						ifFalse: [ SequentialRegrantTest awaitNote: aSymbol ] ]
				under: (BorrowRequest readOnly: buffer) ].
		self note: #keptReturned ].
	^ #ok
]

{ #category : #lending }
SequentialRegrantTest class >> lendInOrder: aBuilder footprint: aFootprint to: members whileHolding: aNumber [
	"Inside a transaction: lend aBuilder to members, one after the other. Those up to the one numbered
	aNumber keep it until the stranger waits, that one also until the other transaction's grant has
	returned; they answer 0 and read nothing, so that the append is no conflict for them. Those after
	it answer how much the stranger has appended."
	^ members
		parallelCollect: [ :i |
			SequentialRegrantTest note: ('member ' , i printString) asSymbol.
			i = 1 ifTrue: [ SequentialRegrantTest note: #one ].
			i <= aNumber ifTrue: [ SequentialRegrantTest member: i sees: #('stranger') ].
			i = aNumber ifTrue: [ SequentialRegrantTest awaitNote: #keptReturned ].
			i > aNumber ifTrue: [ aBuilder size ] ifFalse: [ 0 ] ]
		under: (BorrowRequest sequential: aFootprint)
]

{ #category : #lending }
SequentialRegrantTest class >> lendAgain: aBuilder footprint: aFootprint [
	"Inside a transaction: lend aBuilder to two members, one after the other, each answering how much
	the stranger has appended, and noting it: the note of a run that is discarded stays."
	^ #(1 2)
		parallelCollect: [ :i |
			SequentialRegrantTest member: i sees: #().
			SequentialRegrantTest note: ('again ' , aBuilder size printString) asSymbol.
			aBuilder size ]
		under: (BorrowRequest sequential: aFootprint)
]

{ #category : #fixtures }
SequentialRegrantTest >> whileKeptUntil: aSymbol lend: aBlock [
	"Another transaction keeps the buffer that the stranger's append needs until aSymbol. The append
	first waits for the builder of this process, which aBlock, given the builder and its footprint,
	lends to the members of its own transactions. The first two are lent it although the stranger
	waits. Answer what aBlock answers, everything at its end."
	| exchange keeper stranger parts builder answer |
	Processor activeProcess name: 'lender'.
	exchange := SharedStorage size: 4 initial: nil.
	keeper := self start: [ SequentialRegrantTest keeping: 2 in: exchange until: aSymbol ].
	parts := SequentialRegrantTest party: [ SequentialRegrantTest regionAt: 1 in: exchange ].
	builder := parts at: 3.
	stranger := self start: [
		SequentialRegrantTest
			stranger: 'stranger'
			after: #one
			do: [ builder nextPutAll: 'x' ] ].
	SequentialRegrantTest awaitNote: #kept.
	answer := SequentialRegrantTest party: [ aBlock value: builder value: (parts at: 2) ].
	self assert: #ok equals: stranger value.
	self assert: #ok equals: keeper value.
	self assert: #strangerWaits1 notedBefore: #'member 2'.
	self assert: #'member 2' notedBefore: #strangerWaits2.
	self assert: #strangerWaits2 notedBefore: #strangerDone.
	self assert: 1 equals: builder size.
	^ answer
]

{ #category : #'tests - a stranger passed by' }
SequentialRegrantTest >> testAStrangerPassedByIsWaitedForAsSoonAsItCanGoOn [
	"ADR-020 I.5: another transaction's grant keeps the stranger waiting, so the second and the third
	of six members are granted the builder. That grant returns while the third one holds it: the
	fourth waits for the stranger, and reads what it appended."
	| answer |
	answer := self whileKeptUntil: #'member 3' lend: [ :builder :footprint |
		Transaction atomic: [
			SequentialRegrantTest lendInOrder: builder footprint: footprint to: #(1 2 3 4 5 6) whileHolding: 3 ] ].
	self assert: #(0 0 0 1 1 1) asArray equals: answer.
	self assert: #strangerWaits3 notedBefore: #strangerDone.
	self assert: 0 equals: (self arrivalsAt: #familyDoomed)
]

{ #category : #'tests - a stranger passed by' }
SequentialRegrantTest >> testAStrangerPassedByGoesBeforeTheNextTransactionsLending [
	"§4.16.6: what a stranger that was passed by loses is bounded by the one lending. The other
	transaction's grant returns while the last member runs. The process begins its next transaction at
	once and lends the builder again, three times: the stranger goes before all of them."
	| answers |
	answers := self whileKeptUntil: #'member 2' lend: [ :builder :footprint |
		Transaction atomic: [
			SequentialRegrantTest lendInOrder: builder footprint: footprint to: #(1 2) whileHolding: 2 ].
		#(1 2 3) collect: [ :round |
			Transaction atomic: [ SequentialRegrantTest lendAgain: builder footprint: footprint ] ] ].
	self assert: ((1 to: 3) collect: [ :round | #(1 1) asArray ]) asArray equals: answers asArray.
	self assert: 0 equals: (self arrivalsAt: #'again 0')
]

{ #category : #fixtures }
SequentialRegrantTest >> lendTwiceInOneTransactionWhileKeptUntil: aSymbol whileHolding: aNumber [
	"One transaction lends the builder twice. The stranger, passed by in the first lending, goes before
	the second one: no member of that ever reads an empty builder, not even in a run that is
	discarded."
	| answer |
	answer := self whileKeptUntil: aSymbol lend: [ :builder :footprint |
		Transaction atomic: [
			SequentialRegrantTest lendInOrder: builder footprint: footprint to: #(1 2) whileHolding: aNumber.
			SequentialRegrantTest lendAgain: builder footprint: footprint ] ].
	self assert: #(1 1) asArray equals: answer.
	self assert: 0 equals: (self arrivalsAt: #'again 0')
]

{ #category : #'tests - a stranger passed by' }
SequentialRegrantTest >> testAStrangerPassedByGoesBeforeTheNextLendingOfTheTransaction [
	"As above, the next lending in the same transaction. The other transaction's grant returns while
	the last member of the first lending runs."
	self lendTwiceInOneTransactionWhileKeptUntil: #'member 2' whileHolding: 2
]

{ #category : #'tests - a stranger passed by' }
SequentialRegrantTest >> testTheNextLendingOfTheTransactionIsHeldBackByAStranger [
	"As above, and the other transaction's grant returns only when this one waits. So the second
	lending meets the stranger's registration: the transaction is discarded, waits until the stranger
	has gone, and runs again."
	self lendTwiceInOneTransactionWhileKeptUntil: #lenderWaits whileHolding: 3.
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #'tests - a stranger passed by' }
SequentialRegrantTest >> testAStrangerPassedByHoldsBackTheNextLendingWhileItWaits [
	"As above, and the other transaction's grant returns only when the next lending waits. The
	stranger cannot go on until then, and its registration holds the lending back all the same."
	| answer |
	answer := self whileKeptUntil: #lenderWaits lend: [ :builder :footprint |
		Transaction atomic: [
			SequentialRegrantTest lendInOrder: builder footprint: footprint to: #(1 2) whileHolding: 3 ].
		Transaction atomic: [ SequentialRegrantTest lendAgain: builder footprint: footprint ] ].
	self assert: #(1 1) asArray equals: answer.
	self assert: 0 equals: (self arrivalsAt: #'again 0')
]

{ #category : #waiting }
SequentialRegrantTest class >> isAMemberWaiting [
	"Whether a process without a name is parked on an access: a member that waits before its callback
	begins has none, and every other process of these tests that waits for an access has one."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) isNil and: [ (row at: 4) == #waiting and: [ (row at: 5) == #access ] ] ]
]

{ #category : #waiting }
SequentialRegrantTest class >> isHeld: aString [
	"Whether the process named aString is held at a checkpoint by the test's script."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == #checkpoint ] ] ]
]

{ #category : #lending }
SequentialRegrantTest class >> readInOrder: aControl holdingFor: names [
	"A transaction that lends the storage of aControl in input order; each member answers cell 1, read
	when it begins."
	| shared whole |
	shared := aControl readWrite.
	whole := aControl footprint.
	^ Transaction atomic: [
		#(1 2)
			parallelCollect: [ :i | | seen |
				seen := shared at: 1.
				SequentialRegrantTest member: i holdingFor: (i = 1 ifTrue: [ names ] ifFalse: [ #() ]).
				seen ]
			under: (BorrowRequest sequential: whole) ]
]

{ #category : #tasks }
SequentialRegrantTest class >> lendingIn: exchange for: names [
	"The process 'lender', which makes the storage that it lends, since nobody else can lend it, and
	puts a reference to it into exchange."
	Processor activeProcess name: 'lender'.
	^ self party: [ | control |
		control := SharedStorage managedSize: 1 initial: 0.
		exchange at: 1 put: control readWrite.
		(self readInOrder: control holdingFor: names) asReadOnlyCopy ]
]

{ #category : #fixtures }
SequentialRegrantTest >> whileAMemberWaitsForAStranger: aBlock [
	"The stranger has been woken by the first member's return and is held before its write
	(#awaitBeforeAccess); the second member waits for it. Evaluate aBlock with the task that lends and
	the stranger's; then the stranger is let go. Answer a reference to the storage."
	| exchange script |
	exchange := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #aMemberWaits.
	script checkpoint: #awaitBeforeAccess for: 'stranger' occurrence: 1.
	script checkpoint: #letGo.
	script order: #letGo before: #awaitBeforeAccess.
	self runSchedule: script during: [
		| lender stranger |
		stranger := self start: [
			SequentialRegrantTest
				stranger: 'stranger'
				after: #one
				do: [ (exchange at: 1) at: 1 put: #stranger ] ].
		lender := self start: [ SequentialRegrantTest lendingIn: exchange for: #('stranger') ].
		SequentialRegrantTest waitUntil: [
			SequentialRegrantTest isAMemberWaiting and: [ SequentialRegrantTest isHeld: 'stranger' ] ].
		self assert: #one notedBefore: #strangerWaits1.
		self assert: 0 equals: (self arrivalsAt: #two).
		self assert: 0 equals: (self arrivalsAt: #strangerDone).
		aBlock value: lender value: stranger ].
	^ exchange at: 1
]

{ #category : #'tests - a stranger that can go on' }
SequentialRegrantTest >> testTheTransactionRunsAgainAfterItsMemberWaited [
	"The first member read what the stranger then overwrites. The second one waits for the stranger
	all the same; the transaction meets the conflict after it and runs again, and both members read
	what the stranger wrote."
	self whileAMemberWaitsForAStranger: [ :lender :stranger |
		Checkpoint reach: #letGo.
		self assert: #ok equals: stranger value.
		self assert: #(#stranger #stranger) asArray equals: lender value ].
	self assert: (self arrivalsAt: #atomicRetrying) > 0
]

{ #category : #'tests - a stranger that can go on' }
SequentialRegrantTest >> testAStrangerCancelledWhileTheMemberWaitsForIt [
	"The stranger's registration goes with it: the second member is granted the storage."
	| shared |
	shared := self whileAMemberWaitsForAStranger: [ :lender :stranger |
		stranger cancel.
		self assert: stranger awaitOutcome isCancelled.
		self assert: #(0 0) asArray equals: lender value.
		Checkpoint reach: #letGo ].
	self assert: 1 equals: (self arrivalsAt: #two).
	self assert: 0 equals: (self arrivalsAt: #strangerDone).
	self assert: 0 equals: (shared at: 1)
]

{ #category : #'tests - a stranger that can go on' }
SequentialRegrantTest >> testAStrangerInTheCleanupOfACancelledTask [
	"§8.4, ADR-020 I.5: a cancelled task writes in its cleanup block, where no cancellation is delivered
	any more. It waits there for the first member's grant, and the second member waits for it: nobody
	reads the 0 again."
	| region array whole stranger answer |
	region := SharedRegion create.
	array := region allocateDuring: [ Array with: 0 ].
	whole := region registerSubregionContaining: { array }.
	stranger := self start: [ SequentialRegrantTest writing: array upTo: 1 inTheCleanupAfter: #one ].
	SequentialRegrantTest awaitNote: #idle.
	stranger cancel.
	answer := SequentialRegrantTest party: [
		SequentialRegrantTest readInOrder: 1 from: array under: (BorrowRequest sequential: whole) ].
	self assert: #(1 1 1) asArray equals: answer.
	self assert: 1 equals: (self arrivalsAt: #read0).
	self assert: #strangerWaits1 notedBefore: #strangerDone.
	self assert: stranger awaitOutcome isCancelled
]

{ #category : #'tests - a stranger that can go on' }
SequentialRegrantTest >> testAStrangerWokenWhileTheGrantItWaitsForStands [
	"ADR-020 I.5, its amendment, 'When a registration ends': every further request to cancel the
	stranger wakes it, whether or not the grant it waits for has returned. It looks again and waits on.
	With several workers the grant sometimes returns just between the two; the stranger keeps its place
	all the same, so no member reads again what the one before it has read."
	| exchange stranger lender answer |
	exchange := SharedStorage size: 1 initial: nil.
	lender := self start: [ | region array |
		region := SharedRegion create.
		array := region allocateDuring: [ Array with: 0 ].
		exchange at: 1 put: array.
		SequentialRegrantTest party: [
			SequentialRegrantTest awaitNote: #cancelled.
			(SequentialRegrantTest
				readInOrder: 10
				from: array
				under: (BorrowRequest sequential: (region registerSubregionContaining: { array }))) asReadOnlyCopy ] ].
	SequentialRegrantTest waitUntil: [ (exchange at: 1) notNil ].
	stranger := self start: [
		SequentialRegrantTest writing: (exchange at: 1) upTo: 10 inTheCleanupAfter: #one ].
	SequentialRegrantTest awaitNote: #idle.
	stranger cancel.
	SequentialRegrantTest note: #cancelled.
	SequentialRegrantTest waitUntil: [
		1 to: 20 do: [ :k | stranger cancel ].
		SequentialRegrantTest isNoted: #strangerDone ].
	answer := lender value.
	self assert: #(10 10 10) asArray equals: answer asArray.
	self assert: 1 equals: (self arrivalsAt: #read0).
	1 to: 9 do: [ :k | | readers |
		readers := self arrivalsAt: (#read , k printString) asSymbol.
		self assert: readers <= 1 description: 'the stranger was passed by before it wrote ' , (k + 1) printString ].
	self assert: #strangerWaits1 notedBefore: #strangerDone.
	self assert: stranger awaitOutcome isCancelled
]

{ #category : #'tests - a stranger that can go on' }
SequentialRegrantTest >> testTheTransactionCancelledWhileItsMemberWaits [
	"The member leaves its wait, the transaction returns every grant, and the stranger writes."
	| shared |
	shared := self whileAMemberWaitsForAStranger: [ :lender :stranger |
		lender cancel.
		self assert: lender awaitOutcome isCancelled.
		self assert: 0 equals: (RuntimeDiagnostics leases count: [ :row | (row at: 2) == #transactionLocal ]).
		Checkpoint reach: #letGo.
		self assert: #ok equals: stranger value ].
	self assert: 0 equals: (self arrivalsAt: #two).
	self assert: #stranger equals: (shared at: 1)
]

{ #category : #tasks }
SequentialRegrantTest class >> lendingTwiceIn: exchange [
	"The process 'lender' of a transaction that lends the storage it puts into exchange to a member,
	which lends it on in input order; the first member keeps it until #cancelled. A second transaction
	lends it again. Answer what its members read."
	Processor activeProcess name: 'lender'.
	^ self party: [ | control whole |
		control := SharedStorage managedSize: 1 initial: 0.
		whole := control footprint.
		exchange at: 1 put: control readWrite.
		Transaction atomic: [
			#(1)
				parallelDo: [ :each |
					#(1 2)
						parallelDo: [ :i |
							SequentialRegrantTest member: i holdingFor: (i = 1 ifTrue: [ #('stranger') ] ifFalse: [ #() ]).
							SequentialRegrantTest awaitNote: #cancelled ]
						under: (BorrowRequest sequential: whole) ]
				under: (BorrowRequest mode: #exclusive footprint: { whole } delegation: #partition assignment: #each) ].
		(self readInOrder: control holdingFor: #()) asReadOnlyCopy ]
]

{ #category : #'tests - an enclosing grant' }
SequentialRegrantTest >> testAStrangerCancelledWhileTheEnclosingGrantKeepsItWaiting [
	"The first member holds the storage until the stranger, which waits for it and for the enclosing
	grant, has been cancelled. Nothing of it is left: the second member is granted the storage, and so
	is the next transaction."
	| exchange lender stranger |
	exchange := SharedStorage size: 1 initial: nil.
	stranger := self start: [
		SequentialRegrantTest
			stranger: 'stranger'
			after: #one
			do: [ (exchange at: 1) at: 1 put: #stranger ] ].
	lender := self start: [ SequentialRegrantTest lendingTwiceIn: exchange ].
	SequentialRegrantTest awaitNote: #strangerWaits1.
	self assert: 0 equals: (self arrivalsAt: #two).
	stranger cancel.
	self assert: stranger awaitOutcome isCancelled.
	Checkpoint reach: #cancelled.
	self assert: #(0 0) asArray equals: lender value.
	self assert: 2 equals: (self arrivalsAt: #two).
	self assert: 0 equals: (self arrivalsAt: #strangerDone).
	self assert: 0 equals: (self arrivalsAt: #familyDoomed)
]

{ #category : #tasks }
SequentialRegrantTest class >> keepingAnArrayIn: exchange [
	"The process of another transaction that lends an array of a shared region, put into exchange, until
	the stranger has ended."
	| region array whole |
	region := SharedRegion create.
	array := region allocateDuring: [ Array with: 0 ].
	whole := region registerSubregionContaining: { array }.
	exchange at: 1 put: array.
	self party: [
		Transaction atomic: [
			#(1)
				parallelDo: [ :i |
					SequentialRegrantTest note: #kept.
					SequentialRegrantTest awaitNote: #strangerDone ]
				under: (BorrowRequest readOnly: whole) ] ].
	^ #ok
]

{ #category : #tasks }
SequentialRegrantTest class >> writing: anArray inTheCleanupAfterWaitingIn: exchange [
	"The process 'stranger': it waits to write the array in exchange, is cancelled there, and writes
	anArray in the cleanup block, once the first member of the lending holds that."
	Processor activeProcess name: 'stranger'.
	[ self awaitNote: #kept. (exchange at: 1) at: 1 put: #stranger ] ensure: [
		self awaitNote: #one.
		self note: #strangerBegins.
		anArray at: 1 put: #stranger.
		self note: #strangerDone ]
]

{ #category : #'tests - a stranger that can go on' }
SequentialRegrantTest >> testAStrangerInTheCleanupOfACancelledWait [
	"ADR-020 I.5: the stranger was cancelled while it waited for another transaction's grant, which
	still stands. In its cleanup it waits for the first member's grant alone, so the second member
	waits for it. Nothing of the wait that has ended says otherwise. The members note what they read,
	since the note of a run that is discarded stays."
	| exchange region array whole keeper stranger answer |
	exchange := SharedStorage size: 1 initial: nil.
	region := SharedRegion create.
	array := region allocateDuring: [ Array with: 0 ].
	whole := region registerSubregionContaining: { array }.
	keeper := self start: [ SequentialRegrantTest keepingAnArrayIn: exchange ].
	stranger := self start: [ SequentialRegrantTest writing: array inTheCleanupAfterWaitingIn: exchange ].
	SequentialRegrantTest waitUntil: [ SequentialRegrantTest isWaiting: 'stranger' ].
	self assert: 1 equals: (self arrivalsAt: #kept).
	stranger cancel.
	answer := SequentialRegrantTest party: [
		Transaction atomic: [
			#(1 2 3)
				parallelCollect: [ :i |
					i = 1
						ifTrue: [
							SequentialRegrantTest note: #one; awaitNote: #strangerBegins.
							SequentialRegrantTest member: i sees: #('stranger').
							#none ]
						ifFalse: [
							SequentialRegrantTest member: i sees: #().
							SequentialRegrantTest note: ('read ' , (array at: 1) printString) asSymbol.
							array at: 1 ] ]
				under: (BorrowRequest sequential: whole) ] ].
	self assert: { #none. #stranger. #stranger } equals: answer.
	self assert: 0 equals: (self arrivalsAt: #'read 0').
	self assert: #strangerWaits1 notedBefore: #strangerDone.
	self assert: stranger awaitOutcome isCancelled.
	self assert: #ok equals: keeper value
]

{ #category : #lending }
SequentialRegrantTest class >> addInOrder: aFootprint to: aReference [
	"Inside a transaction: lend the storage of aReference to two members, one after the other. Each
	adds its number to cell 1, the first one after it has seen the stranger wait."
	#(1 2)
		parallelDo: [ :i |
			SequentialRegrantTest member: i holdingFor: (i = 1 ifTrue: [ #('stranger') ] ifFalse: [ #() ]).
			aReference at: 1 put: (aReference at: 1) + i ]
		under: (BorrowRequest sequential: aFootprint)
]

{ #category : #lending }
SequentialRegrantTest class >> add: aFootprint to: aReference enclosed: isEnclosed [
	"As addInOrder:to:, with isEnclosed by a member that was lent the storage and lends it on."
	isEnclosed ifFalse: [ ^ self addInOrder: aFootprint to: aReference ].
	#(1)
		parallelDo: [ :each | SequentialRegrantTest addInOrder: aFootprint to: aReference ]
		under: (BorrowRequest mode: #exclusive footprint: { aFootprint } delegation: #partition assignment: #each)
]

{ #category : #fixtures }
SequentialRegrantTest >> addEnclosed: isEnclosed heldOpen: isHeldOpen [
	"Two members add 1 and 2 to cell 1, which is 0, and a stranger that waits while the first one holds
	the storage stores 100 there. With isHeldOpen the transaction stays open after the lending until
	the stranger has ended; when it runs again the stranger has. Answer cell 1, everything at its end."
	| control shared whole stranger answer |
	control := SharedStorage managedSize: 1 initial: 0.
	shared := control readWrite.
	whole := control footprint.
	stranger := self start: [
		SequentialRegrantTest
			stranger: 'stranger'
			after: #one
			do: [ shared at: 1 put: 100 ] ].
	answer := SequentialRegrantTest party: [
		Transaction atomic: [
			SequentialRegrantTest add: whole to: shared enclosed: isEnclosed.
			isHeldOpen ifTrue: [ SequentialRegrantTest awaitNote: #strangerDone ].
			#committed ] ].
	self assert: #committed equals: answer.
	self assert: #ok equals: stranger value.
	self assert: #one notedBefore: #strangerWaits1.
	self assert: #strangerWaits1 notedBefore: #strangerDone.
	^ shared at: 1
]

{ #category : #fixtures }
SequentialRegrantTest >> addWhileHeldOpenEnclosed: isEnclosed [
	"The stranger has written before the transaction commits, so what the members read first does not
	hold any more: the transaction runs again, and they add to the 100."
	| value |
	value := self addEnclosed: isEnclosed heldOpen: true.
	self assert: 103 equals: value.
	self assert: (self arrivalsAt: #atomicRetrying) > 0
]

{ #category : #fixtures }
SequentialRegrantTest >> addFreelyEnclosed: isEnclosed [
	"The transaction may commit before the stranger writes, which leaves 100, or after it: 103. With
	any other value a write was lost, or one was seen without the other."
	| value |
	value := self addEnclosed: isEnclosed heldOpen: false.
	self
		assert: (value = 100 or: [ value = 103 ])
		description: 'cell 1 is ' , value printString , ', neither 100 nor 103: a write is lost or half seen'
]

{ #category : #'tests - members that write' }
SequentialRegrantTest >> testMembersThatWriteBesideAStranger [
	"§4.16.6, §16.3: neither the writes of the members nor the one of the stranger, which has its place
	before or after the transaction, are lost."
	self addWhileHeldOpenEnclosed: false
]

{ #category : #'tests - members that write' }
SequentialRegrantTest >> testMembersThatWriteUnderAnEnclosingGrant [
	"As above, the stranger passed by until the enclosing grant has returned."
	self addWhileHeldOpenEnclosed: true
]

{ #category : #'tests - members that write' }
SequentialRegrantTest >> testMembersThatWriteFreelyBesideAStranger [
	"As above, the transaction committing before the stranger writes or after it."
	self addFreelyEnclosed: false
]

{ #category : #'tests - members that write' }
SequentialRegrantTest >> testMembersThatWriteFreelyUnderAnEnclosingGrant [
	"As above, under an enclosing grant."
	self addFreelyEnclosed: true
]
