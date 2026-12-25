"The explicit return of a lease and the transactions of its holder (spec §4.16.1, §4.11.5, §4.16.2,
§3.4.1; ADR-019 H.3, ADR-020 H.7 as amended for 0.10.0; the §34.3 'General combinations' bullets):
an ordinary grant does not end while a transaction of its holder is open, and a transaction-local
one ends only at its child's settlement, so an explicit return inside a transaction signals
TransactionEffectError before effect, whatever the lease.

- F-34.3-237: an ordinary lease — a borrow, an explicit and a default allocation lease — refused,
  the grant in force and the issuer suspended until the return after the transaction.
- F-34.3-238: a lease returned before the transaction refused inside it all the same, a no-op
  outside.
- F-34.3-239: a callback's transaction-local lease refused, its access and the exclusion going on
  until its establishment.
- F-34.3-240, F-34.3-241, F-34.3-242: an ordinary lease in force across an abort, an internal retry
  and a commit, the issuer reading nothing tentative; a transaction-local grant ended before the
  publication.
- F-34.3-243: a write behind an ordinary read-only lease waiting until the transaction ended and the
  lease returned.
- F-34.3-244: an explicit return outside a transaction waiting for a descendant inside one, whose
  writes the issuer finds all or not at all.

The test process issues the ordinary leases; the borrower is a fork that runs a class-side method.
Checkpoints alone order the two: each reaches one and awaits the other's (Checkpoint reach:, await:),
so no script holds anybody."
Class {
	#name : #ConformanceLeaseReturnTest,
	#superclass : #ConformanceTransactionLocalCase,
	#category : 'Conformance-TransactionLocal'
}

{ #category : #borrowers }
ConformanceLeaseReturnTest class >> returnInsideAndAfter: data authority: anAuthority log: aLog [
	"F-34.3-237's borrower: write data inside a transaction and try to return each of its leases there
	— the borrow, the explicit and the default allocation lease —, hold the transaction open while
	the issuer looks, commit, let the issuer look again, then return the borrow and the explicit
	allocation lease and let it read."
	| borrow growth refusals |
	self named: 'borrower237'.
	borrow := anAuthority leases first.
	growth := anAuthority allocationNamed: #growth.
	refusals := Transaction atomic: [
		| faults |
		data at: 1 put: #tentative.
		faults := {
			self faultOf: [ borrow return ].
			self faultOf: [ growth return ].
			self faultOf: [ AllocationDomain defaultLease return ] }.
		self note: #refused237.
		Checkpoint await: #issuerTried237.
		data at: 1 put: #committed.
		faults ].
	refusals do: [ :each | self logEntry: each in: aLog ].
	self logEntry: borrow isReturned in: aLog.
	self logEntry: growth isReturned in: aLog.
	self note: #committed237.
	Checkpoint await: #issuerTriedAgain237.
	self logEntry: (self faultOf: [ borrow return. growth return ]) in: aLog.
	self logEntry: borrow isReturned in: aLog.
	self logEntry: growth isReturned in: aLog.
	self note: #returned237.
	Checkpoint await: #issuerRead237.
	^ #done
]

{ #category : #borrowers }
ConformanceLeaseReturnTest class >> returnAReturnedLease: anAuthority log: aLog [
	"F-34.3-238's borrower: return a borrow and an allocation lease, try both again inside a
	transaction and once more after it."
	| borrow growth |
	borrow := anAuthority leases first.
	growth := anAuthority allocationNamed: #growth.
	borrow return.
	growth return.
	(Transaction atomic: [
		{ self faultOf: [ borrow return ]. self faultOf: [ growth return ] } ])
			do: [ :each | self logEntry: each in: aLog ].
	self logEntry: borrow return == borrow in: aLog.
	self logEntry: growth return == growth in: aLog.
	^ #done
]

{ #category : #callbacks }
ConformanceLeaseReturnTest class >> returningMember: aReference authority: anAuthority [
	"F-34.3-239's member, holding aReference's storage exclusively and an allocation lease #growth: it
	waits until the writer is parked, tries to return its borrow, the allocation lease and its default
	lease, notes #refused239 and answers the faults, what its access to the storage meets then and
	whether the writer still waits."
	| faults access |
	self named: 'member239'.
	self note: #memberHolds239.
	self awaitAccessWaitOf: 'writer239' orNote: #writerWrote239.
	faults := {
		self faultOf: [ anAuthority leases first return ].
		self faultOf: [ (anAuthority allocationNamed: #growth) return ].
		self faultOf: [ AllocationDomain defaultLease return ] }.
	self note: #refused239.
	access := self faultOf: [ aReference at: 1 ].
	^ faults , { access. self awaitAccessWaitOf: 'writer239' orNote: #writerWrote239 }
]

{ #category : #borrowers }
ConformanceLeaseReturnTest class >> abortHolding: data authority: anAuthority log: aLog [
	"F-34.3-240's borrower: write data inside a transaction, let the issuer look, fail the transaction,
	log what data holds then and whether the lease has returned, let the issuer look again, and return
	the lease."
	| borrow |
	self named: 'borrower240'.
	borrow := anAuthority leases first.
	self
		logEntry: ([ Transaction atomic: [
				data at: 1 put: #tentative.
				self note: #written240.
				Checkpoint await: #issuerTried240.
				Error signal: 'the transaction aborts' ].
			#committed ]
				on: Error
				do: [ :e | e return: #aborted ])
		in: aLog.
	self logEntry: (data at: 1) in: aLog.
	self logEntry: borrow isReturned in: aLog.
	self note: #aborted240.
	Checkpoint await: #issuerTriedAgain240.
	self logEntry: (self faultOf: [ borrow return ]) in: aLog.
	self note: #returned240.
	Checkpoint await: #issuerRead240.
	^ #done
]

{ #category : #borrowers }
ConformanceLeaseReturnTest class >> retryHolding: data reading: aTrigger authority: anAuthority log: aLog [
	"F-34.3-241's borrower: a transaction that reads aTrigger, adds one to data's count, notes
	#attempted241, waits until the issuer has written aTrigger and reads it again: stale in the first
	attempt, which is therefore retried. The second attempt lets the issuer look before it commits.
	Logs the trigger the committed attempt read and whether the lease has returned."
	| seen |
	self named: 'borrower241'.
	seen := Transaction atomic: [
		aTrigger at: 1.
		data at: 1 put: (data at: 1) + 1.
		self note: #attempted241.
		Checkpoint await: #triggerWritten241.
		aTrigger at: 1.
		self note: #reattempted241.
		Checkpoint await: #issuerTried241.
		aTrigger at: 1 ].
	self logEntry: seen in: aLog.
	self logEntry: anAuthority leases first isReturned in: aLog.
	anAuthority leases first return.
	self note: #returned241.
	Checkpoint await: #issuerRead241.
	^ #done
]

{ #category : #borrowers }
ConformanceLeaseReturnTest class >> commitHolding: data publishingTo: aCell authority: anAuthority log: aLog [
	"F-34.3-242's borrower, the manager of a storage whose reference it hands out through aCell: in a
	transaction it writes data and lends the storage exclusively to one member, which writes it; after
	the commit it logs whether its ordinary lease has returned and how many transaction-local grants
	live, lets the issuer look, and returns the lease."
	| borrow control storage plan |
	self named: 'borrower242'.
	borrow := anAuthority leases first.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	plan := BorrowRequest exclusive: control footprint.
	aCell at: 1 put: storage.
	Transaction atomic: [
		data at: 1 put: #borrower.
		#(1) parallelDo: [ :i | storage at: 1 put: #member ] under: plan ].
	self logEntry: borrow isReturned in: aLog.
	self logEntry: (RuntimeDiagnostics leases count: [ :row | (row at: 2) == #transactionLocal ]) in: aLog.
	self note: #committed242.
	Checkpoint await: #issuerTried242.
	borrow return.
	self note: #returned242.
	Checkpoint await: #issuerRead242.
	^ #done
]

{ #category : #tasks }
ConformanceLeaseReturnTest class >> writeWaiting: aReference tag: aString [
	"The waiting writer, role 'writer<aString>': once #borrowerRead<aString> is noted, write #issuer
	into cell 1 of aReference with awaitAt:put:, which an ordinary grant suspends without a fault, and
	note #writerWrote<aString>."
	self named: 'writer' , aString.
	Checkpoint await: ('borrowerRead' , aString) asSymbol.
	aReference awaitAt: 1 put: #issuer.
	self note: 'writerWrote' , aString.
	^ #written
]

{ #category : #borrowers }
ConformanceLeaseReturnTest class >> readHolding: aReference authority: anAuthority log: aLog [
	"F-34.3-243's borrower, holding aReference's storage read-only: a transaction reads the cell, waits
	until the writer is parked and reads the cell again; after the commit the writer waits still; then
	the lease is returned."
	| reads |
	self named: 'borrower243'.
	reads := Transaction atomic: [
		| first parked |
		first := aReference at: 1.
		self note: #borrowerRead243.
		parked := self awaitAccessWaitOf: 'writer243' orNote: #writerWrote243.
		{ first. parked. aReference at: 1 } ].
	reads do: [ :each | self logEntry: each in: aLog ].
	self note: #committed243.
	self logEntry: (self awaitAccessWaitOf: 'writer243' orNote: #writerWrote243) in: aLog.
	self note: #returning243.
	anAuthority leases first return.
	^ #done
]

{ #category : #borrowers }
ConformanceLeaseReturnTest class >> returnAboveATransaction: data ending: aSymbol tag: aString authority: anAuthority log: aLog [
	"F-34.3-244's borrower, holding both slots of data exclusively: it lends them to a fork of its own,
	whose transaction writes both and is held before its end — #commit or #abort, as aSymbol says —,
	and returns its lease meanwhile: the return waits for the fork."
	| borrow |
	self named: 'borrower' , aString.
	borrow := anAuthority leases first.
	^ TaskScope run: [ :scope |
		scope
			fork: [
				self named: 'descendant' , aString.
				[ Transaction atomic: [
					data at: 1 put: #first.
					data at: 2 put: #second.
					self note: 'written' , aString.
					Checkpoint await: ('issuerTried' , aString) asSymbol.
					aSymbol == #abort ifTrue: [ Error signal: 'the transaction aborts' ] ] ]
						on: Error
						do: [ :e | e return: nil ].
				self note: 'ended' , aString ]
			under: (BorrowRequest exclusive: borrow footprint).
		Checkpoint await: ('written' , aString) asSymbol.
		self note: 'returning' , aString.
		borrow return.
		self note: 'returned' , aString.
		self logEntry: borrow isReturned in: aLog.
		Checkpoint await: ('issuerRead' , aString) asSymbol.
		scope join.
		#done ]
]

{ #category : #fixtures }
ConformanceLeaseReturnTest >> arrayWith: anObject in: aRegion [
	"A fresh Array of one slot holding anObject, a member of aRegion."
	^ aRegion allocateDuring: [ Array with: anObject ]
]

{ #category : #tests }
ConformanceLeaseReturnTest >> testAnOrdinaryLeaseIsNotReturnedInsideATransaction [
	<conforms: 'F-34.3-237'>
	| region data footprint log |
	"§34.3 'an explicit return of an ordinary lease inside a transaction signaling
	TransactionEffectError before effect, the grant staying in force and the issuer's conflicting access
	remaining suspended'; §4.16.1 (the rule holds for every lease, 'ordinary or transaction-local, borrow
	or allocation'), §4.21.9. The borrower's returns of its borrow, its explicit allocation lease and its
	default one are refused inside its transaction; the issuer meets AccessSuspended while the
	transaction is open and after its commit; the returns after it succeed, and the issuer reads the
	committed value while the borrower still runs."
	region := OwnedRegion create.
	data := self arrayWith: #before in: region.
	footprint := region registerRangeOf: data from: 1 length: 1.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceLeaseReturnTest returnInsideAndAfter: data authority: authority log: log ]
			under: (BorrowRequest exclusive: footprint) , (AllocationRequest into: OwnedRegion create named: #growth).
		Checkpoint await: #refused237.
		self assert: #AccessSuspended equals: (self class faultOf: [ data at: 1 ]).
		Checkpoint reach: #issuerTried237.
		Checkpoint await: #committed237.
		self assert: #AccessSuspended equals: (self class faultOf: [ data at: 1 ]).
		Checkpoint reach: #issuerTriedAgain237.
		Checkpoint await: #returned237.
		self assert: #committed equals: (data at: 1).
		data at: 1 put: #issuer.
		Checkpoint reach: #issuerRead237.
		scope join ].
	self
		assert: #(#TransactionEffectError #TransactionEffectError #TransactionEffectError false false #ok true true) asArray
		equals: (self entriesOf: log).
	self assert: #issuer equals: (data at: 1)
]

{ #category : #tests }
ConformanceLeaseReturnTest >> testAReturnedLeaseIsRefusedInsideATransaction [
	<conforms: 'F-34.3-238'>
	| region data footprint log |
	"§34.3 'the same signal for an explicit return, inside a transaction, of a lease that was returned
	before the transaction began'; §4.16.1 ('It holds whether or not the transaction has accessed the
	footprint, and for a lease that has already been returned'). Outside a transaction a second return
	stays a no-op that answers the lease. For a borrow and for an allocation lease."
	region := OwnedRegion create.
	data := self arrayWith: #before in: region.
	footprint := region registerRangeOf: data from: 1 length: 1.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceLeaseReturnTest returnAReturnedLease: authority log: log ]
			under: (BorrowRequest exclusive: footprint) , (AllocationRequest into: region named: #growth).
		scope join ].
	self
		assert: #(#TransactionEffectError #TransactionEffectError true true) asArray
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceLeaseReturnTest >> testATransactionLocalLeaseIsNotReturnedByItsCallback [
	<conforms: 'F-34.3-239'>
	| control storage plan log script var answer |
	"§34.3 'an explicit return of a transaction-local lease by its callback signaling
	TransactionEffectError, the grant ending at the callback's settlement'; §4.16.1, §4.16.5, §4.21.9. A
	member holds a storage exclusively and an allocation lease while an ordinary writer waits for the
	storage: its returns of the borrow, the allocation lease and its default lease are refused, its own
	access goes on and the writer still waits; the owner returns the grant (#leaseReturned) at the
	member's establishment, and only then does the write land."
	self class named: 'manager239'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	plan := (BorrowRequest exclusiveEach: { control footprint })
		, (AllocationRequest into: OwnedRegion create named: #growth).
	log := self newLog.
	script := ScheduleScript named: #localReturnRefused.
	script checkpoint: #memberHolds239 for: 'member239' occurrence: 1.
	script checkpoint: #writerBegins239 for: 'writer239'.
	script order: #memberHolds239 before: #writerBegins239.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ ConformanceTransactionLocalCase write: #after into: storage tag: '239' log: log ].
		answer := Transaction atomic: [
			(#(1)
				parallelCollect: [ :i :authority | ConformanceLeaseReturnTest returningMember: storage authority: authority ]
				under: plan) first ].
		self assert: #ok equals: writer observation value ].
	self
		assert: #(#TransactionEffectError #TransactionEffectError #TransactionEffectError #ok true) asArray
		equals: answer.
	self assert: #after equals: (storage at: 1).
	self assert: { #ok } equals: (self entriesOf: log).
	self assertPassOf: #refused239 occurrence: 1 before: #childEstablished occurrence: 1.
	self assertPassOf: #refused239 occurrence: 1 before: #leaseReturned occurrence: 1.
	self assertPassOf: #leaseReturned occurrence: 1 before: #writerWrote239 occurrence: 1
]

{ #category : #tests }
ConformanceLeaseReturnTest >> testAnOrdinaryLeaseOutlastsAnAbort [
	<conforms: 'F-34.3-240'>
	| region data footprint log |
	"§34.3 'an ordinary exclusive lease held across a transaction that aborts remaining in force, the
	issuer never observing a tentative write, and the lease returning explicitly after the transaction';
	§4.16.1 ('Retry and abort of the transaction leave the lease in force'), §3.4.1. The issuer meets
	AccessSuspended while the transaction holds its write and after the abort, which restored the
	value; after the explicit return it reads the value from before the transaction."
	region := OwnedRegion create.
	data := self arrayWith: #before in: region.
	footprint := region registerRangeOf: data from: 1 length: 1.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceLeaseReturnTest abortHolding: data authority: authority log: log ]
			under: (BorrowRequest exclusive: footprint).
		Checkpoint await: #written240.
		self assert: #AccessSuspended equals: (self class faultOf: [ data at: 1 ]).
		Checkpoint reach: #issuerTried240.
		Checkpoint await: #aborted240.
		self assert: #AccessSuspended equals: (self class faultOf: [ data at: 1 ]).
		Checkpoint reach: #issuerTriedAgain240.
		Checkpoint await: #returned240.
		self assert: #before equals: (data at: 1).
		Checkpoint reach: #issuerRead240.
		scope join ].
	self assert: #(#aborted #before false #ok) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceLeaseReturnTest >> testAnOrdinaryLeaseOutlastsAnInternalRetry [
	<conforms: 'F-34.3-241'>
	| region data footprint trigger log |
	"§34.3 (internal retry) 'an ordinary lease remaining in force across an internal retry of its
	borrower's transaction'; §4.16.1, §4.16.2. The issuer writes a trigger the borrower's transaction
	has read, which is therefore retried; in the second attempt the borrower still writes the footprint
	and the issuer meets AccessSuspended; the count the issuer reads after the return holds one
	increment, the discarded attempt's having been undone."
	region := OwnedRegion create.
	data := self arrayWith: 0 in: region.
	footprint := region registerRangeOf: data from: 1 length: 1.
	trigger := self newCell: 0.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				ConformanceLeaseReturnTest retryHolding: data reading: trigger authority: authority log: log ]
			under: (BorrowRequest exclusive: footprint).
		Checkpoint await: #attempted241.
		self assert: #AccessSuspended equals: (self class faultOf: [ data at: 1 ]).
		trigger at: 1 put: 1.
		Checkpoint reach: #triggerWritten241.
		Checkpoint await: #reattempted241.
		self assert: 2 equals: (self arrivalsAt: #attempted241).
		self assert: #AccessSuspended equals: (self class faultOf: [ data at: 1 ]).
		Checkpoint reach: #issuerTried241.
		Checkpoint await: #returned241.
		self assert: 1 equals: (data at: 1).
		Checkpoint reach: #issuerRead241.
		scope join ].
	self assert: #(1 false) asArray equals: (self entriesOf: log).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #tests }
ConformanceLeaseReturnTest >> testAnOrdinaryLeaseOutlastsAPublication [
	<conforms: 'F-34.3-242'>
	| region data footprint cell log |
	"§34.3 'an ordinary lease held across a transaction that commits remaining in force after the
	publication, and a transaction-local grant established inside that transaction having ended before
	it: the issuer of the ordinary lease staying suspended until the return, and an external access to
	the footprint of the transaction-local grant proceeding from the publication'; §4.11.6, §4.16.1,
	§4.16.5. The borrower's transaction writes the borrowed slot and lends a storage of its own to a
	member. After the commit no transaction-local grant lives: the issuer reads the member's value from
	the storage and writes there, while the borrowed slot stays suspended until the lease returns."
	region := OwnedRegion create.
	data := self arrayWith: #before in: region.
	footprint := region registerRangeOf: data from: 1 length: 1.
	cell := self newCell: nil.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				ConformanceLeaseReturnTest commitHolding: data publishingTo: cell authority: authority log: log ]
			under: (BorrowRequest exclusive: footprint).
		Checkpoint await: #committed242.
		self assert: #AccessSuspended equals: (self class faultOf: [ data at: 1 ]).
		self assert: #member equals: ((cell at: 1) at: 1).
		self assert: #ok equals: (self class faultOf: [ (cell at: 1) at: 1 put: #external ]).
		self assert: #external equals: ((cell at: 1) at: 1).
		Checkpoint reach: #issuerTried242.
		Checkpoint await: #returned242.
		self assert: #borrower equals: (data at: 1).
		Checkpoint reach: #issuerRead242.
		scope join ].
	self assert: #(false 0) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceLeaseReturnTest >> testAWriteWaitsForTheReturnOfAReadOnlyLease [
	<conforms: 'F-34.3-243'>
	| control storage log |
	"§34.3 'a write to the footprint of an ordinary read-only lease staying suspended until the
	borrower's transaction has ended and the lease has returned, so that every read of the transaction
	precedes it'; §4.16.1, §4.15.5, §4.14.2. The borrower's transaction reads the storage before and
	while a writer waits (awaitAt:put:) and finds one value; the writer waits on after the commit and
	writes once the lease is returned."
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	log := self newLog.
	TaskScope run: [ :scope |
		| writer |
		scope
			fork: [ :authority | ConformanceLeaseReturnTest readHolding: storage authority: authority log: log ]
			under: (BorrowRequest readOnly: control footprint).
		writer := Task execute: [ ConformanceLeaseReturnTest writeWaiting: storage tag: '243' ].
		self assert: #written equals: writer observation value.
		scope join ].
	self assert: #(#before true #before true) asArray equals: (self entriesOf: log).
	self assert: #issuer equals: (storage at: 1).
	self assertPassOf: #committed243 occurrence: 1 before: #returning243 occurrence: 1.
	self assertPassOf: #returning243 occurrence: 1 before: #writerWrote243 occurrence: 1
]

{ #category : #tests }
ConformanceLeaseReturnTest >> testAReturnWaitsForADescendantsTransaction [
	<conforms: 'F-34.3-244'>
	"§34.3 'an explicit return outside a transaction waiting for a descendant that uses delegated
	authority inside a transaction, the issuer observing that descendant's writes published or not at
	all'; §4.16.1 ('The return waits for that descendant's settlement, and so for the end of its
	transaction'). The borrower returns its lease while its fork's transaction has written both slots:
	the return ends after the transaction has (#ended<tag> before #returned<tag>); until then the issuer
	meets AccessSuspended, and afterwards it reads both writes of a committed transaction and neither of
	an aborted one."
	#(#(#commit '244c' #first #second) #(#abort '244a' #before #before)) do: [ :round |
		| region data footprint log tag |
		tag := round at: 2.
		region := OwnedRegion create.
		data := region allocateDuring: [ Array with: #before with: #before ].
		footprint := region registerRangeOf: data from: 1 length: 2.
		log := self newLog.
		TaskScope run: [ :scope |
			scope
				fork: [ :authority |
					ConformanceLeaseReturnTest
						returnAboveATransaction: data
						ending: round first
						tag: tag
						authority: authority
						log: log ]
				under: (BorrowRequest exclusive: footprint delegation: #partition).
			Checkpoint await: ('returning' , tag) asSymbol.
			self waitUntil: [ self class isProcessNamed: 'borrower' , tag waitingOn: #lease ].
			self assert: #AccessSuspended equals: (self class faultOf: [ data at: 1 ]).
			Checkpoint reach: ('issuerTried' , tag) asSymbol.
			Checkpoint await: ('returned' , tag) asSymbol.
			self assert: (round at: 3) equals: (data at: 1).
			self assert: (round at: 4) equals: (data at: 2).
			Checkpoint reach: ('issuerRead' , tag) asSymbol.
			scope join ].
		self assert: #(true) asArray equals: (self entriesOf: log).
		self assertPassOf: ('ended' , tag) asSymbol occurrence: 1 before: ('returned' , tag) asSymbol occurrence: 1 ]
]
