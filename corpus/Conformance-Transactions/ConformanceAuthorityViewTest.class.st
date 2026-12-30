"The view of an attempt while grants come and go (spec §3.4.1 'Authority that arrives during an
attempt', §4.14.2, §16.3, §16.5; ADR-019 C.2, D.3; the §34.3 'Transaction isolation' bullets): an
established transaction made each access at a position of the committed history at which no ordinary
grant suspends it, and met each AccessSuspended at a position at which one does. So none holds an
access that was refused and the same access succeeding after the grant returned.

- F-34.3-245, F-34.3-246, F-34.3-249: the issuer's transaction open while an exclusive borrow, a
  read-only one or an allocation lease returns.
- F-34.3-250, F-34.3-251: an access refused and then repeated, and a refusal followed by anything
  that needs a later view: the attempt runs again.
- F-34.3-252: the same for a third process that holds a writable reference, the borrow returning at
  each point of its transaction.
- F-34.3-253: a slot read before an exclusive borrow of it began, and a transaction that would be
  established while the borrow is live.
- F-34.3-453, F-34.3-454: a flag read, then awaitAt: on the lent slot, at every pair of points of
  the borrower's sequence.
- Without a row of its own: the same for a plan and for an allocation that a grant refuses, for a
  borrow of a whole region that a child's default allocation lease refuses, for an AllocationRequest
  that a return permits, and for an allocation into a shared region that its manager lends as a whole
  before the transaction ends; and for a slot that was read while its object was in no subregion, a
  former member of one or never registered, and that is lent in a new one, while a read of an object
  beside it stands.

The storage is of four kinds (storageOf:): an object of an owned region, lent by its subregion
(#owned) or by its slot (#range), an object of a shared region (#region) and a SharedStorage
(#cells). Checkpoints alone order the processes: an attempt that runs again passes each await: at
once, and its arrivals, which no rollback undoes, count the attempts."
Class {
	#name : #ConformanceAuthorityViewTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #accesses }
ConformanceAuthorityViewTest class >> readSlot: anObject [
	^ anObject at: 1
]

{ #category : #accesses }
ConformanceAuthorityViewTest class >> writeSlot: anObject [
	anObject at: 1 put: 2
]

{ #category : #accesses }
ConformanceAuthorityViewTest class >> lend: aFootprint [
	"Lend aFootprint to the one iteration of a parallel loop."
	#(1) parallelDo: [ :i | i ] under: (BorrowRequest exclusive: aFootprint)
]

{ #category : #accesses }
ConformanceAuthorityViewTest class >> allocateIn: aRegion [
	aRegion allocateDuring: [ Array new: 1 ]
]

{ #category : #accesses }
ConformanceAuthorityViewTest class >> growIn: aRegion [
	"Give the one iteration of a parallel loop the growth of aRegion."
	#(1) parallelDo: [ :i | i ] under: (AllocationRequest into: aRegion named: #growth)
]

{ #category : #rounds }
ConformanceAuthorityViewTest class >> mark: aSymbol round: aString [
	"The checkpoint name of aSymbol in the round aString."
	^ (aSymbol , aString) asSymbol
]

{ #category : #rounds }
ConformanceAuthorityViewTest class >> issuerRound: aString of: anObject under: aRequest trying: aSelector [
	"A child borrows anObject as aRequest says. The issuer's transaction reads a flag, 0, tries the
	access aSelector and lets the child go on, which sets the flag, reads the slot, writes it unless
	the borrow is read-only, and returns the borrow; then the transaction makes the access again.
	Answers { what the transaction saw: the flag, the first outcome, the second one, the slot. what
	the child read }."
	| flag writes |
	flag := SharedStorage size: 1 initial: 0.
	writes := aRequest mode == #exclusive.
	^ TaskScope run: [ :scope | | borrower attempt |
		borrower := scope
			fork: [ :authority | | seen |
				Checkpoint await: (self mark: #tried round: aString).
				flag at: 1 put: 1.
				seen := anObject at: 1.
				writes ifTrue: [ anObject at: 1 put: 1 ].
				authority leases first return.
				Checkpoint reach: (self mark: #returned round: aString).
				seen ]
			under: aRequest.
		attempt := Transaction atomic: [ | first refused again |
			first := flag at: 1.
			refused := self faultOf: [ self perform: aSelector with: anObject ].
			self note: 'met' , aString , refused.
			Checkpoint reach: (self mark: #tried round: aString).
			Checkpoint await: (self mark: #returned round: aString).
			again := self faultOf: [ self perform: aSelector with: anObject ].
			{ first. refused. again. anObject at: 1 } ].
		{ attempt. borrower value } ]
]

{ #category : #rounds }
ConformanceAuthorityViewTest class >> refusedRound: aString of: anObject under: aRequest thenSetting: aCell trying: aSelector then: aBlock [
	"A child borrows anObject as aRequest says; the issuer's transaction tries the access aSelector,
	waits until the child has returned the borrow and set aCell, and answers what aBlock answers for
	the first outcome."
	^ TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				Checkpoint await: (self mark: #tried round: aString).
				authority leases first return.
				aCell at: 1 put: 1.
				Checkpoint reach: (self mark: #returned round: aString) ]
			under: aRequest.
		Transaction atomic: [ | first |
			first := self faultOf: [ self perform: aSelector with: anObject ].
			Checkpoint reach: (self mark: #tried round: aString).
			Checkpoint await: (self mark: #returned round: aString).
			aBlock value: first ] ]
]

{ #category : #rounds }
ConformanceAuthorityViewTest class >> returnRound: aString of: aFootprint thenTrying: aSelector with: anObject [
	"A child borrows aFootprint. The issuer's transaction reads a flag, 0, and lets the child set it and
	return the borrow; then it makes the access aSelector, which only the return permits. Answers the
	flag and the outcome of the access as the transaction saw them."
	| flag |
	flag := SharedStorage size: 1 initial: 0.
	^ TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				Checkpoint await: (self mark: #read round: aString).
				flag at: 1 put: 1.
				authority leases first return.
				Checkpoint reach: (self mark: #returned round: aString) ]
			under: (BorrowRequest exclusive: aFootprint).
		Transaction atomic: [ | first |
			first := flag at: 1.
			Checkpoint reach: (self mark: #read round: aString).
			Checkpoint await: (self mark: #returned round: aString).
			{ first. self faultOf: [ self perform: aSelector with: anObject ] } ] ]
]

{ #category : #rounds }
ConformanceAuthorityViewTest class >> lendWholeBesideAChildThatGrows: aBoolean first: aSymbol [
	"A child's default allocation lease has a region as its destination, in which the child allocates
	if aBoolean. It holds a borrow in another region too, so that its settlement passes #leaseReturned
	when both have ended. The owner's transaction first lends the whole region, which the live lease
	refuses (§4.21.6), for the aSymbol #plan, or reads a flag, 0, for #flag; it lets the child set the
	flag and settle, and lends the whole region then. Answers the two outcomes."
	| region whole other flag |
	region := OwnedRegion create.
	whole := region control wholeRegionFootprint.
	other := OwnedRegion create.
	flag := SharedStorage size: 1 initial: 0.
	^ TaskScope run: [ :scope |
		region allocateDuring: [
			scope
				fork: [
					aBoolean ifTrue: [ Array new: 1 ].
					Checkpoint reach: #growing.
					Checkpoint await: #tried.
					flag at: 1 put: 1 ]
				under: (BorrowRequest exclusive: other control wholeRegionFootprint) ].
		Checkpoint await: #growing.
		Transaction atomic: [ | first |
			first := aSymbol == #plan
				ifTrue: [ self faultOf: [ self lend: whole ] ]
				ifFalse: [ flag at: 1 ].
			self note: 'met' , first printString.
			Checkpoint reach: #tried.
			Checkpoint await: #leaseReturned.
			{ first. self faultOf: [ self lend: whole ] } ] ]
]

{ #category : #rounds }
ConformanceAuthorityViewTest class >> pass: aSymbol of: aString returningAt: aPoint [
	"Arrive at the point aSymbol of the round aString, and wait there for the borrow's return when
	aPoint names it."
	Checkpoint reach: (self mark: aSymbol round: aString).
	aSymbol == aPoint ifTrue: [ Checkpoint await: (self mark: #returned round: aString) ]
]

{ #category : #tasks }
ConformanceAuthorityViewTest class >> writeTwice: aReference round: aString returningAt: aPoint [
	"F-34.3-252's writer: write the slot, and on AccessSuspended write it again in the handler.
	Answers the outcome of the first write -> that of the second, nil without one."
	^ Transaction atomic: [ | var second first |
		second := nil.
		self pass: #begun of: aString returningAt: aPoint.
		first := [ self writeSlot: aReference. #ok ]
			on: AccessSuspended
			do: [ :e |
				self pass: #refused of: aString returningAt: aPoint.
				second := self faultOf: [ self writeSlot: aReference ].
				e return: e class name asSymbol ].
		self pass: #ended of: aString returningAt: aPoint.
		first -> second ]
]

{ #category : #tasks }
ConformanceAuthorityViewTest class >> try: aSelector on: anObject flag: aFlag publishing: aCell round: aString [
	"F-34.3-253's transaction: the access aSelector, then, once the borrower has set it, the flag,
	which it writes into aCell. Answers #published or the refusal that ended it, noted either way."
	| outcome |
	outcome := [ Transaction atomic: [
			self perform: aSelector with: anObject.
			Checkpoint reach: (self mark: #tried round: aString).
			Checkpoint await: (self mark: #flagWritten round: aString).
			aCell at: 1 put: (aFlag at: 1) ].
		#published ]
			on: OwnershipError
			do: [ :e | e return: e class name asSymbol ].
	Checkpoint reach: (self mark: #outcome round: aString).
	^ outcome
]

{ #category : #tasks }
ConformanceAuthorityViewTest class >> readFlag: aFlag at: i thenAwait: aReference at: j round: aString [
	"F-34.3-453's transaction, the process 'waiter<aString>': read the flag before the borrower's
	step i and evaluate awaitAt: before its step j. Answers the flag -> the slot."
	| answer |
	Processor activeProcess name: 'waiter' , aString.
	answer := Transaction atomic: [ | flag |
		Checkpoint await: (self mark: #step round: aString , '.' , i printString).
		flag := aFlag at: 1.
		Checkpoint reach: (self mark: #flagRead round: aString).
		Checkpoint await: (self mark: #step round: aString , '.' , j printString).
		flag -> (aReference awaitAt: 1) ].
	Checkpoint reach: (self mark: #answered round: aString).
	^ answer
]

{ #category : #tasks }
ConformanceAuthorityViewTest class >> step: k round: aString i: i j: j [
	"The borrower's arrival before its step k: it lets the reader read the flag there (k = i), and
	waits there until the reader waits for the slot or has its answer (k = j)."
	Checkpoint reach: (self mark: #step round: aString , '.' , k printString).
	k = i ifTrue: [ Checkpoint await: (self mark: #flagRead round: aString) ].
	k = j ifTrue: [
		[ (RuntimeDiagnostics checkpointTrace includes: (self mark: #answered round: aString))
			or: [ RuntimeDiagnostics processes anySatisfy: [ :row |
				(row at: 2) = ('waiter' , aString) and: [ (row at: 5) == #access ] ] ] ]
					whileFalse: [ Processor yield ] ]
]

{ #category : #rounds }
ConformanceAuthorityViewTest >> attemptsBesideARegistrationOfFormerMembers: former round: aString [
	"The attempts of a transaction that reads an object of a shared region and writes elsewhere, while another
	object of the region is registered: a former member of a subregion, or one that was in none."
	| region other object cell reader |
	region := SharedRegion create.
	other := region allocateDuring: [ Array with: 5 ].
	object := region allocateDuring: [ Array with: 0 ].
	former ifTrue: [ region control unregister: (region control registerSubregionContaining: { object }) ].
	cell := SharedStorage size: 1 initial: 0.
	reader := [
		Transaction atomic: [ | read |
			read := other at: 1.
			cell at: 1 put: read.
			Checkpoint reach: (ConformanceAuthorityViewTest mark: #read round: aString).
			Checkpoint await: (ConformanceAuthorityViewTest mark: #registered round: aString).
			read ] ] future.
	Checkpoint await: (self class mark: #read round: aString).
	region control registerSubregionContaining: { object }.
	Checkpoint reach: (self class mark: #registered round: aString).
	self check: 5 equals: reader value round: aString.
	self assert: 5 equals: (cell at: 1).
	^ self arrivalsAt: ('read' , aString) asSymbol
]

{ #category : #checking }
ConformanceAuthorityViewTest >> check: expected equals: actual round: aString [
	self
		assert: expected = actual
		description: aString , ': expected ' , expected printString , ' but was ' , actual printString
]

{ #category : #fixtures }
ConformanceAuthorityViewTest >> storageOf: aSymbol [
	"{ an object with one slot holding 0, read by at: and written by at:put:. its footprint }, of the
	kind aSymbol names (class comment)."
	| region array |
	aSymbol == #cells ifTrue: [ | control |
		control := SharedStorage managedSize: 1 initial: 0.
		^ { control readWrite. control footprint } ].
	region := aSymbol == #region ifTrue: [ SharedRegion create ] ifFalse: [ OwnedRegion create ].
	array := region allocateDuring: [ Array with: 0 ].
	^ { array.
		aSymbol == #range
			ifTrue: [ region registerRangeOf: array from: 1 length: 1 ]
			ifFalse: [ region registerSubregionContaining: (Array with: array) ] }
]

{ #category : #fixtures }
ConformanceAuthorityViewTest >> kinds [
	^ #(#owned #range #region #cells)
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testAnExclusiveGrantReturnsUnderAnOpenTransaction [
	<conforms: 'F-34.3-245'>
	"§34.3 'an issuer whose transaction is open when an exclusive grant returns: no transaction being
	established with a shared read that precedes the borrower's later shared write and a read of the
	footprint as the borrower left it'. The first attempt has read the flag's 0 and met the
	suspension; the established one holds the flag and the slot as the borrower left them."
	self kinds do: [ :kind | | storage round answer |
		storage := self storageOf: kind.
		round := '245' , kind.
		answer := self class
			issuerRound: round of: (storage at: 1)
			under: (BorrowRequest exclusive: (storage at: 2)) trying: #readSlot:.
		self check: { #(1 #ok #ok 1) asArray. 0 } equals: answer round: round.
		self assert: 2 equals: (self arrivalsAt: ('tried' , round) asSymbol).
		self assert: 1 equals: (self arrivalsAt: ('met' , round , 'AccessSuspended') asSymbol) ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testAReadOnlyGrantReturnsUnderAnOpenTransaction [
	<conforms: 'F-34.3-246'>
	"§34.3 'an issuer whose transaction is open when a read-only grant returns: a write to the
	footprint signaling AccessSuspended under a view that does not contain the return, and no
	transaction being established with a shared read that precedes a borrower's later shared write and
	a write to the footprint that the borrower read after that shared write'. The borrower read 0
	after it set the flag, so the transaction that wrote 2 comes after it and has read the flag's 1."
	self kinds do: [ :kind | | storage round answer |
		storage := self storageOf: kind.
		round := '246' , kind.
		answer := self class
			issuerRound: round of: (storage at: 1)
			under: (BorrowRequest readOnly: (storage at: 2)) trying: #writeSlot:.
		self check: { #(1 #ok #ok 2) asArray. 0 } equals: answer round: round.
		self assert: 2 equals: (self arrivalsAt: ('tried' , round) asSymbol).
		self assert: 1 equals: (self arrivalsAt: ('met' , round , 'AccessSuspended') asSymbol) ]
]

{ #category : #rounds }
ConformanceAuthorityViewTest class >> growthRound: aString in: aRegion [
	"A child allocates an Array holding 0 under an allocation lease into aRegion and hands it over
	through a slot whose borrow it returns; the owner's transaction reads a flag, 0, tries to read the
	Array and lets the child go on, which sets the flag, writes the Array and returns the lease; then
	the transaction reads the Array again. Answers the flag and the two outcomes it saw, and what the
	Array held."
	| slots footprint flag |
	slots := aRegion allocateDuring: [ Array new: 1 ].
	footprint := aRegion registerSubregionContaining: (Array with: slots).
	flag := SharedStorage size: 1 initial: 0.
	^ TaskScope run: [ :scope | | node |
		scope
			fork: [ :authority | | growth mine |
				growth := authority allocationNamed: #growth.
				mine := growth allocateDuring: [ Array with: 0 ].
				slots at: 1 put: mine.
				authority leases first return.
				Checkpoint reach: (self mark: #installed round: aString).
				Checkpoint await: (self mark: #tried round: aString).
				flag at: 1 put: 1.
				mine at: 1 put: 1.
				growth return.
				Checkpoint reach: (self mark: #returned round: aString) ]
			under: (BorrowRequest exclusive: footprint) , (AllocationRequest into: aRegion named: #growth).
		Checkpoint await: (self mark: #installed round: aString).
		node := slots at: 1.
		Transaction atomic: [ | first refused again |
			first := flag at: 1.
			refused := self faultOf: [ node at: 1 ].
			self note: 'met' , aString , refused.
			Checkpoint reach: (self mark: #tried round: aString).
			Checkpoint await: (self mark: #returned round: aString).
			again := self faultOf: [ node at: 1 ].
			{ first. refused. again. node at: 1 } ] ]
]

{ #category : #rounds }
ConformanceAuthorityViewTest class >> newLoanRound: aString reading: anInteger [
	"The transaction of another process reads a slot of a shared region's object and lets the manager go on,
	which registers the object in a subregion with two others and lends that exclusively. The borrower sets a
	flag and keeps the loan until the transaction has ended, which reads the flag last. Answers what the
	established transaction saw of the slot. The first two of the three objects were each in a subregion that
	has ended, the third never in any, and anInteger says which is read. With the registration nothing of
	the ended ones is left; a collection and new regions come before the loan."
	| region objects object flag reader new others |
	region := SharedRegion create.
	objects := (1 to: 3) collect: [ :i | region allocateDuring: [ Array with: 0 ] ].
	object := objects at: anInteger.
	flag := SharedStorage size: 1 initial: 0.
	1 to: 2 do: [ :i | region control unregister: (region control registerSubregionContaining: { objects at: i }) ].
	reader := [ | seen |
		seen := Transaction atomic: [ | read |
			read := ConformanceAuthorityViewTest faultOf: [ object at: 1 ].
			Checkpoint reach: (ConformanceAuthorityViewTest mark: #slotRead round: aString).
			Checkpoint await: (ConformanceAuthorityViewTest mark: #flagSet round: aString).
			(flag at: 1) = 1 ifTrue: [ read ] ifFalse: [ #beforeTheFlag ] ].
		Checkpoint reach: (ConformanceAuthorityViewTest mark: #ended round: aString).
		seen ] future.
	Checkpoint await: (self mark: #slotRead round: aString).
	new := region control registerSubregionContaining: objects asArray.
	2 timesRepeat: [ RuntimeDiagnostics collectGarbage ].
	others := (1 to: 4) collect: [ :i | OwnedRegion create ].
	TaskScope run: [ :scope |
		scope
			fork: [
				flag at: 1 put: 1.
				Checkpoint reach: (ConformanceAuthorityViewTest mark: #flagSet round: aString).
				Checkpoint await: (ConformanceAuthorityViewTest mark: #ended round: aString) ]
			under: (BorrowRequest exclusive: new).
		scope join ].
	others do: [ :each | each allocateDuring: [ Array new: 1 ] ].
	^ reader value
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testAReadGivesWayToALoanInANewSubregion [
	"§4.13.5, §4.14.2, §3.4.1: the flag is set under the loan, so a transaction that saw it comes after the loan
	began, and the read of the slot is suspended there. The first attempt had read the slot. The members of
	a subregion that has ended are no exception: their next registration withdraws what was read, of each
	object that it names, whatever they were in before."
	1 to: 3 do: [ :read | | round |
		round := 'newLoan' , read printString.
		self check: #AccessSuspended equals: (self class newLoanRound: round reading: read) round: round.
		self assert: 2 equals: (self arrivalsAt: ('slotRead' , round) asSymbol) ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testFormerMembersAreRegisteredBesideATransaction [
	"§4.13.5, §16.8: a transaction that has read another object of the region, and written elsewhere, is not
	begun again when former members are registered anew. When an object that was in no subregion is registered it
	is, since what was read of any of these is recorded together. Two places may share an ownership record by
	coincidence, and an attempt more is permitted then (§16.7.1; ADR-019 D.1): the least of three rounds counts."
	#(true false) do: [ :former | | attempts |
		attempts := (1 to: 3) collect: [ :each |
			self attemptsBesideARegistrationOfFormerMembers: former round: 'beside' , former printString , each printString ].
		self
			assert: (former ifTrue: [ 1 ] ifFalse: [ 2 ])
			equals: (attempts inject: attempts first into: [ :least :next | least min: next ]) ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testAnAllocationLeaseReturnsUnderAnOpenTransaction [
	<conforms: 'F-34.3-249'>
	"§34.3 'the same for a destination owner whose transaction is open when an allocation lease
	returns, and the surviving allocations of that lease'."
	self check: #(1 #ok #ok 1) asArray equals: (self class growthRound: '249' in: OwnedRegion create) round: '249'.
	self assert: 2 equals: (self arrivalsAt: #tried249).
	self assert: 1 equals: (self arrivalsAt: #met249AccessSuspended)
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testNoTransactionHoldsARefusalAndTheAccessSucceeding [
	<conforms: 'F-34.3-250'>
	"§34.3 'no established transaction containing both an access rejected for want of authority and a
	later success of the same access through authority that arrived meanwhile'. The transaction reads
	nothing else, so nothing but the refusal can make its view stale: a read under an exclusive
	borrow, a write under an exclusive and under a read-only one."
	self kinds do: [ :kind |
		{ #(#exclusive #readSlot:). #(#exclusive #writeSlot:). #(#readOnly #writeSlot:) } do: [ :case |
			| storage round selector answer |
			storage := self storageOf: kind.
			selector := case at: 2.
			round := '250' , kind , (case at: 1) , selector.
			answer := self class
				refusedRound: round of: (storage at: 1)
				under: (BorrowRequest mode: (case at: 1) footprint: (storage at: 2) delegation: #none assignment: #single)
				thenSetting: self newFlag
				trying: selector
				then: [ :first |
					{ first. self class faultOf: [ self class perform: selector with: (storage at: 1) ] } ].
			self check: #(#ok #ok) asArray equals: answer round: round.
			self assert: 2 equals: (self arrivalsAt: ('tried' , round) asSymbol) ] ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testAnAttemptThatMetARefusalIsNotEstablishedAfterTheReturn [
	<conforms: 'F-34.3-251'>
	"§34.3 'an attempt that has observed such a rejection being recovered, and not established at a
	position that follows the event'. After the return the transaction writes a shared cell, which
	places it after the return, or reads a cell written after the return, whose value it answers: in
	both cases the refusal does not hold there, and the attempt runs again."
	self kinds do: [ :kind |
		#(#write #read) do: [ :way | | storage cell round answer |
			storage := self storageOf: kind.
			cell := self newFlag.
			round := '251' , kind , way.
			answer := self class
				refusedRound: round of: (storage at: 1)
				under: (BorrowRequest readOnly: (storage at: 2))
				thenSetting: cell
				trying: #writeSlot:
				then: [ :first |
					way == #write ifTrue: [ cell at: 1 put: 2 ] ifFalse: [ cell at: 1 ].
					first ].
			self check: #ok equals: answer round: round.
			self check: 2 equals: (self arrivalsAt: ('tried' , round) asSymbol) round: round ] ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testAWriteIsNeverRefusedAndThenDoneInItsHandler [
	<conforms: 'F-34.3-252'>
	"§34.3 'a transaction of a process that holds a writable shared reference handling AccessSuspended
	for a write under a read-only borrow of another process and repeating the write in the handler, the
	borrow returning at any point: the established transaction containing the write without a rejection,
	or a rejection of both writes, and never a rejection followed by the write'. Three processes: the
	manager of the storage, the borrower and the writer; the borrow returns before the first write, in
	the handler before the second, or after it."
	#(#cells #region) do: [ :kind |
		#(#begun #refused #ended) do: [ :point | | storage object round outcome |
			storage := self storageOf: kind.
			object := storage at: 1.
			round := '252' , kind , point.
			outcome := TaskScope run: [ :scope | | writer |
				scope
					fork: [ :authority |
						Checkpoint await: (ConformanceAuthorityViewTest mark: point round: round).
						authority leases first return.
						Checkpoint reach: (ConformanceAuthorityViewTest mark: #returned round: round) ]
					under: (BorrowRequest readOnly: (storage at: 2)).
				writer := Task execute: [
					ConformanceAuthorityViewTest writeTwice: object round: round returningAt: point ].
				writer observation value ].
			self
				assert: ({ #ok -> nil. #AccessSuspended -> #AccessSuspended } includes: outcome)
				description: round , ' ' , outcome printString.
			self
				assert: (outcome key == #ok ifTrue: [ 2 ] ifFalse: [ 0 ])
				equals: (object at: 1).
			point == #ended ifFalse: [ self check: #ok equals: outcome key round: round ] ] ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testNoTransactionIsEstablishedWhileABorrowOfWhatItReadIsLive [
	<conforms: 'F-34.3-253'>
	"§34.3 'a transaction that reads a slot of shared storage, then a shared flag, and writes a shared
	cell, while another process takes an ordinary exclusive borrow of that storage, writes the flag,
	and reads the cell before it returns the borrow: the borrower never reading what a transaction
	wrote that had read the slot without a suspension and the flag as the borrower wrote it'. The
	transaction writes the flag it read, so the borrower must not find 1 in the cell. Its access is
	suspended when it runs again."
	#(#cells #region) do: [ :kind | | storage round |
		storage := self storageOf: kind.
		round := '253' , kind.
		self
			check: #(0 #AccessSuspended) asArray
			equals: (self establishing: #readSlot: on: (storage at: 1) underABorrowOf: (storage at: 2) round: round)
			round: round ]
]

{ #category : #rounds }
ConformanceAuthorityViewTest >> establishing: aSelector on: anObject underABorrowOf: aFootprint round: aString [
	"Another process's transaction makes the access aSelector; then a child borrows aFootprint
	exclusively and sets a flag, which the transaction reads and writes into a cell. Answers { what
	the child read in the cell before it returned the borrow. how the transaction ended }."
	| flag cell |
	flag := self newFlag.
	cell := self newFlag.
	^ TaskScope run: [ :scope | | other borrower |
		other := Task execute: [
			ConformanceAuthorityViewTest try: aSelector on: anObject flag: flag publishing: cell round: aString ].
		Checkpoint await: ('tried' , aString) asSymbol.
		borrower := scope
			fork: [ :authority | | seen |
				flag at: 1 put: 1.
				Checkpoint reach: (ConformanceAuthorityViewTest mark: #flagWritten round: aString).
				Checkpoint await: (ConformanceAuthorityViewTest mark: #outcome round: aString).
				seen := cell at: 1.
				authority leases first return.
				seen ]
			under: (BorrowRequest exclusive: aFootprint).
		{ borrower value. other observation value } ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testNoTransactionIsEstablishedWhileTheRegionItAllocatedInIsLent [
	"§4.12.2, §3.4.1: an allocation is a write of the region, so a transaction that allocated in a
	shared region is not established while the whole region is lent exclusively: F-34.3-253's
	schedule with an allocation in the place of the read."
	| region |
	region := SharedRegion create.
	self
		check: #(0 #AccessSuspended) asArray
		equals: (self
			establishing: #allocateIn: on: region
			underABorrowOf: region control wholeRegionFootprint round: 'Growth')
		round: 'Growth'
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testNoTransactionHoldsARefusedAllocationAndItsSuccess [
	"§4.12.2, §4.14.2: F-34.3-250's schedule for an allocation into a region that is lent as a whole."
	{ OwnedRegion. SharedRegion } do: [ :class | | region round answer |
		region := class create.
		round := 'Allocation' , class name.
		answer := self class
			refusedRound: round of: region
			under: (BorrowRequest readOnly: region control wholeRegionFootprint)
			thenSetting: self newFlag
			trying: #allocateIn:
			then: [ :first | { first. self class faultOf: [ self class allocateIn: region ] } ].
		self check: #(#ok #ok) asArray equals: answer round: round.
		self check: 2 equals: (self arrivalsAt: ('tried' , round) asSymbol) round: round ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testNoTransactionHoldsARefusedPlanAndItsSuccess [
	"§4.15.6, §4.14.2: F-34.3-250's schedule for a plan that lends what is lent already."
	self kinds do: [ :kind | | storage round answer |
		storage := self storageOf: kind.
		round := 'Plan' , kind.
		answer := self class
			refusedRound: round of: (storage at: 2)
			under: (BorrowRequest exclusive: (storage at: 2))
			thenSetting: self newFlag
			trying: #lend:
			then: [ :first | { first. self class faultOf: [ self class lend: (storage at: 2) ] } ].
		self check: #(#ok #ok) asArray equals: answer round: round.
		self check: 2 equals: (self arrivalsAt: ('tried' , round) asSymbol) round: round ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testNoTransactionHoldsAWholeRegionRefusedAndLent [
	"§4.21.6, §3.4.1, §4.14.2: F-34.3-250's schedule for a borrow of a whole region that a child's
	default allocation lease refuses; the child never allocates, so its lease has no storage."
	self
		check: #(#ok #ok) asArray
		equals: (self class lendWholeBesideAChildThatGrows: false first: #plan)
		round: 'no storage'.
	self assert: 1 equals: (self arrivalsAt: #'met#BorrowConflict').
	self assert: 2 equals: (self arrivalsAt: #tried)
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testNoTransactionHoldsAGrownRegionRefusedAndLent [
	"The same with a child that allocates: its lease has storage beneath the lent region."
	self
		check: #(#ok #ok) asArray
		equals: (self class lendWholeBesideAChildThatGrows: true first: #plan)
		round: 'storage'.
	self assert: 1 equals: (self arrivalsAt: #'met#BorrowConflict').
	self assert: 2 equals: (self arrivalsAt: #tried)
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testAWholeRegionIsLentInAViewWithTheEndOfTheLastDefaultLease [
	"§3.4.1: the end of the child's lease permits the borrow, so the transaction that makes it holds
	what the child wrote before."
	self
		check: #(1 #ok) asArray
		equals: (self class lendWholeBesideAChildThatGrows: false first: #flag)
		round: 'flag'.
	self assert: 1 equals: (self arrivalsAt: #met0).
	self assert: 2 equals: (self arrivalsAt: #tried)
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testGrowthIsPermittedInAViewWithTheReturn [
	"§3.4.1, §4.12.2: the issuer of an AllocationRequest, and one that allocates itself, may grow its
	region again because the borrow of the whole region has returned: it holds what the borrower wrote
	before."
	#(#growIn: #allocateIn:) do: [ :selector | | region |
		region := OwnedRegion create.
		self
			check: #(1 #ok) asArray
			equals: (self class
				returnRound: selector of: region control wholeRegionFootprint
				thenTrying: selector with: region)
			round: selector.
		self check: 2 equals: (self arrivalsAt: ('read' , selector) asSymbol) round: selector ]
]

{ #category : #rounds }
ConformanceAuthorityViewTest >> waitingRound: aString writes: writes i: i j: j [
	"A borrower of a storage takes an exclusive borrow of it (its step 1 comes after), sets the flag,
	writes the slot with each of writes and returns the borrow; a transaction reads the flag before
	step i and evaluates awaitAt: before step j. Answers what the transaction saw."
	| storage reference flag steps |
	storage := self storageOf: #cells.
	reference := storage at: 1.
	flag := self newFlag.
	steps := writes size + 3.
	^ TaskScope run: [ :scope | | reader |
		reader := Task execute: [
			ConformanceAuthorityViewTest readFlag: flag at: i thenAwait: reference at: j round: aString ].
		ConformanceAuthorityViewTest step: 0 round: aString i: i j: j.
		scope
			fork: [ :authority |
				ConformanceAuthorityViewTest step: 1 round: aString i: i j: j.
				flag at: 1 put: 1.
				writes doWithIndex: [ :each :k |
					ConformanceAuthorityViewTest step: k + 1 round: aString i: i j: j.
					reference at: 1 put: each ].
				ConformanceAuthorityViewTest step: steps - 1 round: aString i: i j: j.
				authority leases first return.
				ConformanceAuthorityViewTest step: steps round: aString i: i j: j ]
			under: (BorrowRequest exclusive: (storage at: 2)).
		reader observation value ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testAWaitingReadNeverMixesTheFlagAndTheSlotOfABorrow [
	<conforms: 'F-34.3-453'>
	"§34.3 'a process that takes an ordinary exclusive borrow of shared storage, writes a shared flag,
	writes a slot of the storage, and returns the borrow, while a transaction of another process reads
	the flag and then evaluates awaitAt: on the slot: no established transaction having read the flag
	as the borrower wrote it and the slot as it was before the borrow'."
	0 to: 4 do: [ :i | i to: 4 do: [ :j | | seen |
		seen := self waitingRound: '453.' , i printString , j printString writes: #(1) i: i j: j.
		self
			assert: ({ 0 -> 0. 1 -> 1 } includes: seen)
			description: i printString , ' ' , j printString , ' ' , seen printString ] ]
]

{ #category : #tests }
ConformanceAuthorityViewTest >> testAWaitingReadNeverFindsAValueReplacedUnderTheBorrow [
	<conforms: 'F-34.3-454'>
	"§34.3 'the same with two writes of the slot under the borrow: an established transaction reading
	the slot as it was before the borrow or as it was at the return, and never the value that the
	borrower replaced under the borrow'."
	0 to: 5 do: [ :i | i to: 5 do: [ :j | | seen |
		seen := self waitingRound: '454.' , i printString , j printString writes: #(1 2) i: i j: j.
		self
			assert: ({ 0 -> 0. 1 -> 2 } includes: seen)
			description: i printString , ' ' , j printString , ' ' , seen printString ] ]
]
