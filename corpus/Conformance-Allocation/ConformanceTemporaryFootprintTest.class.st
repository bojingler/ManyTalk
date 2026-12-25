"Temporary fresh-storage footprints (spec §4.23; ADR-018 C.7, B.4 step 4; the §34.3 bullets of
'Required illustrative outcome'): a builder holding an allocation lease describes ranges or slots
of an object in its own fresh storage — all or none —, lends them to structured children through
the ordinary borrow plans (BorrowRequest exclusive:, exclusiveEach:) and regains them as those
children return; the descriptors grant nothing by possession, die with the lease that issued
them and never migrate to an ancestor (§4.23.6).

- F-34.3-134 ('temporary-footprint batch rejection without partial establishment'): overlapping,
  out-of-range and uncovered specifications establish no descriptor; a valid batch establishes
  all of its descriptors.
- F-34.3-136 ('temporary range borrows excluding the allocating builder through retained
  aliases'), order builderAliasDuringRangeBorrow: while two workers hold the two ranges, the
  builder's aliases into them fault — through the object and through a holder node — while the
  storage outside the ranges stays the builder's; each range comes back with its worker's
  lease (#leaseReturned), R-4.23.9-01's shape. The builder's faults are AccessSuspended — its
  allocation lease is its authority, the workers' leases suspend it —, a worker's beyond its
  own range OwnershipError (ADR-019 I.1).
- F-34.3-137 ('allocation-lease consolidation not preserving descendant temporary descriptors'):
  a descendant's descriptors are invalid once its lease returned, a borrow of them is refused,
  and the builder describes the consolidated storage anew under its own lease.

Children report through SharedStorage logs and the class-side helpers here and in
ConformanceAllocationCase, never through the test case. Written by WS-D4 (round 1, ADR-018 N) as
skeletons; the tests run since WS-F3.6, F-34.3-137's since WS-A8's slice A8.5, which checks a
dead temporary descriptor (InvalidFootprint, §4.23.7) before the issuer's authority."
Class {
	#name : #ConformanceTemporaryFootprintTest,
	#superclass : #ConformanceAllocationCase,
	#category : 'Conformance-Allocation'
}

{ #category : #probing }
ConformanceTemporaryFootprintTest class >> valueOrFault: aBlock [
	"aBlock's value, or the name of the authority or boundary error it signalled as a Symbol
	(#AccessSuspended for an OwnershipError of suspended authority, ADR-019 I.1)."
	^ [ aBlock value ]
		on: OwnershipError, BoundaryViolation
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #builders }
ConformanceTemporaryFootprintTest class >> buildAndLendWith: growth log: aLog [
	"F-34.3-136's builder, holding growth: lend the ranges 1-3 and 4-6 of a fresh Array of 8 to
	two workers (forkAll:under: with exclusiveEach:) and probe its own aliases into the Array —
	directly and through a holder node referring to it — while they hold them and after the
	second has returned its lease; slots 7 and 8 belong to no range."
	| buffer holder ranges |
	Processor activeProcess name: 'builder136'.
	buffer := growth allocateDuring: [ Array new: 8 ].
	holder := growth allocateDuring: [ ConformanceGraphNode payload: #holder ].
	holder children: buffer.
	ranges := growth temporaryDisjointRangesOf: buffer specifications: #(#(1 3) #(4 3)).
	^ TaskScope run: [ :scope |
		scope
			forkAll: {
				[ Processor activeProcess name: 'worker136a'.
				  Checkpoint reach: #firstRangeWritten.
				  ConformanceAllocationCase logEntry: (ConformanceTemporaryFootprintTest valueOrFault: [ buffer at: 4 put: #a ]) in: aLog.
				  ConformanceAllocationCase logEntry: (ConformanceTemporaryFootprintTest valueOrFault: [ buffer at: 8 ]) in: aLog.
				  1 to: 3 do: [ :i | buffer at: i put: #a ].
				  #a ].
				[ Processor activeProcess name: 'worker136b'.
				  Checkpoint reach: #secondRangeWritten.
				  4 to: 6 do: [ :i | buffer at: i put: #b ].
				  #b ] }
			under: (BorrowRequest exclusiveEach: ranges).
		ConformanceAllocationCase logEntry: (self valueOrFault: [ buffer at: 2 ]) in: aLog.
		ConformanceAllocationCase logEntry: (self valueOrFault: [ buffer at: 5 put: #builder ]) in: aLog.
		ConformanceAllocationCase logEntry: (self valueOrFault: [ holder children at: 5 ]) in: aLog.
		ConformanceAllocationCase logEntry: (self valueOrFault: [ buffer at: 8 put: #builder ]) in: aLog.
		Checkpoint reach: #builderProbed.
		Checkpoint reach: #builderProbedAgain.
		ConformanceAllocationCase logEntry: (self valueOrFault: [ buffer at: 2 ]) in: aLog.
		ConformanceAllocationCase logEntry: (self valueOrFault: [ buffer at: 5 ]) in: aLog.
		ConformanceAllocationCase logEntry: (self valueOrFault: [ holder children at: 2 ]) in: aLog.
		ConformanceAllocationCase logEntry: (self valueOrFault: [ buffer at: 7 put: #builder ]) in: aLog.
		Checkpoint reach: #secondProbeDone.
		scope join.
		ConformanceAllocationCase logEntry: (self valueOrFault: [ holder children at: 2 ]) in: aLog.
		ConformanceAllocationCase logEntry: buffer = #(#a #a #a #b #b #b #builder #builder) asArray in: aLog.
		#built ]
]

{ #category : #builders }
ConformanceTemporaryFootprintTest class >> consolidateDescriptorsWith: growth log: aLog [
	"F-34.3-137's builder, holding growth: a descendant describes two ranges of a
	buffer in its own fresh storage and hands buffer and descriptors back; once it has settled the
	builder holds the consolidated buffer, but the descendant's descriptors are dead."
	| handed buffer old refusal fresh |
	handed := TaskScope run: [ :scope |
		| descendant |
		descendant := scope
			fork: [ :authority |
				| own made ranges |
				own := authority allocationNamed: #growth.
				made := own allocateDuring: [ Array new: 4 ].
				ranges := own temporaryDisjointRangesOf: made specifications: #(#(1 2) #(3 2)).
				ConformanceAllocationCase logEntry: (ranges allSatisfy: [ :each | each isTemporary and: [ each isValid ] ]) in: aLog.
				own allocateDuring: [ Array with: made with: (ranges at: 1) with: (ranges at: 2) ] ]
			under: (AllocationRequest fromLease: growth named: #growth).
		scope join.
		descendant value ].
	buffer := handed at: 1.
	old := Array with: (handed at: 2) with: (handed at: 3).
	ConformanceAllocationCase logEntry: (self valueOrFault: [ buffer at: 1 put: #consolidated ]) in: aLog.
	ConformanceAllocationCase logEntry: (old noneSatisfy: [ :each | each isValid ]) in: aLog.
	refusal := TaskScope run: [ :scope |
		ConformanceAllocationCase faultOf: [
			scope
				fork: [ ConformanceAllocationCase logEntry: #lentADeadDescriptor in: aLog ]
				under: (BorrowRequest exclusive: (old at: 1)) ] ].
	ConformanceAllocationCase logEntry: refusal in: aLog.
	fresh := growth temporaryDisjointRangesOf: buffer specifications: #(#(1 2) #(3 2)).
	ConformanceAllocationCase logEntry: (fresh allSatisfy: [ :each | each isTemporary and: [ each isValid ] ]) in: aLog.
	TaskScope run: [ :scope |
		scope fork: [ buffer at: 3 put: #worked ] under: (BorrowRequest exclusive: (fresh at: 2)).
		scope join ].
	ConformanceAllocationCase logEntry: (buffer at: 3) in: aLog.
	^ #redescribed
]

{ #category : #tests }
ConformanceTemporaryFootprintTest >> testRejectedBatchesEstablishNoTemporaryFootprint [
	<conforms: 'F-34.3-134'>
	| region log footprints |
	"§34.3 'temporary-footprint batch rejection without partial establishment'; §4.23.4: the
	descriptors of one establishment become established together or none do (ADR-018 C.7). A
	builder holding an allocation lease allocates an Array of 8 and a node in its fresh storage
	and asks for temporary ranges of the Array: two overlapping specifications and one past the
	end are refused with InvalidFootprint, ranges of a child-private Array outside its fresh
	storage are refused too (InvalidFootprint or OwnershipError: §4.23.4 names no error), and the
	slot form refuses an index past the node's three slots; none of them leaves a descriptor
	(ledgerCounts' temporary footprints unchanged). A valid batch of two ranges and one of two
	slots then establish all four descriptors, temporary and valid; when the builder's lease has
	returned with its settlement, the count is back where it was."
	region := OwnedRegion create.
	log := self newLog.
	footprints := self temporaryFootprints.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| growth buffer node private before ranges slots |
				growth := authority allocationNamed: #growth.
				buffer := growth allocateDuring: [ Array new: 8 ].
				node := growth allocateDuring: [ ConformanceGraphNode payload: #node ].
				private := Array new: 8.
				before := RuntimeDiagnostics ledgerCounts at: 15.
				ConformanceAllocationCase
					logEntry: (ConformanceAllocationCase faultOf: [ growth temporaryDisjointRangesOf: buffer specifications: #(#(1 4) #(3 4)) ])
					in: log.
				ConformanceAllocationCase
					logEntry: (ConformanceAllocationCase faultOf: [ growth temporaryDisjointRangesOf: buffer specifications: #(#(1 4) #(7 4)) ])
					in: log.
				ConformanceAllocationCase
					logEntry: (#(#InvalidFootprint #OwnershipError) includes: (ConformanceAllocationCase faultOf: [ growth temporaryDisjointRangesOf: private specifications: #(#(1 4) #(5 4)) ]))
					in: log.
				ConformanceAllocationCase
					logEntry: (ConformanceAllocationCase faultOf: [ growth temporarySlotsOf: node indices: #(1 4) ])
					in: log.
				ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 15) - before in: log.
				ranges := growth temporaryDisjointRangesOf: buffer specifications: #(#(1 4) #(5 4)).
				slots := growth temporarySlotsOf: node indices: #(1 3).
				ConformanceAllocationCase logEntry: ranges size + slots size in: log.
				ConformanceAllocationCase
					logEntry: ((ranges , slots) allSatisfy: [ :each | each isTemporary and: [ each isValid ] ])
					in: log.
				ConformanceAllocationCase logEntry: (RuntimeDiagnostics ledgerCounts at: 15) - before in: log.
				#described ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self
		assert: #(#InvalidFootprint #InvalidFootprint true #InvalidFootprint 0 4 true 4) asArray
		equals: (self entriesOf: log).
	self assert: footprints equals: self temporaryFootprints
]

{ #category : #tests }
ConformanceTemporaryFootprintTest >> testBuilderAliasDuringRangeBorrow [
	<conforms: 'F-34.3-136'>
	| region log script |
	"§34.3 'temporary range borrows excluding the allocating builder through retained aliases';
	§4.23.5: while an exclusive temporary-footprint borrow is active the issuing builder's
	overlapping access is suspended, sibling access is prohibited, accesses through retained
	aliases stay checked and each borrower receives only its own footprint; §4.23.9 and
	R-4.23.9-01's shape (ADR-018 C.7; B.4 step 4: range grants are checked per object and index,
	never cached; B.7: exclusiveEach: gives footprint i to fork i). Order
	builderAliasDuringRangeBorrow: the builder allocates an Array of 8 and a holder node referring
	to it in its fresh storage, describes the ranges 1-3 and 4-6 and lends them to two workers.
	While both hold their leases, before writing, the builder faults on slot 2 and slot 5 — through
	the Array and through the holder — and still writes slot 8, which no range covers. The second
	worker writes its range and settles; once its lease has returned (#leaseReturned) the builder
	reads #b in slot 5 while slot 2 still faults, and writes slot 7. The first worker then faults
	on slot 4, no longer lent to anyone but the builder, and on slot 8, and writes its own range;
	after the join the builder reaches every slot: #a #a #a #b #b #b #builder #builder. The
	builder's faults are AccessSuspended, the first worker's OwnershipError (§4.23.5 'the issuing
	builder's overlapping access is suspended'; ADR-019 I.1)."
	region := OwnedRegion create.
	log := self newLog.
	script := ScheduleScript named: #builderAliasDuringRangeBorrow.
	script thread: 'builder136' sequence: #(#builderProbed #builderProbedAgain #secondProbeDone).
	script checkpoint: #secondRangeWritten for: 'worker136b'.
	script checkpoint: #leaseReturned for: 'worker136b' occurrence: 1.
	script checkpoint: #firstRangeWritten for: 'worker136a'.
	script order: #builderProbed before: #secondRangeWritten.
	script order: #secondRangeWritten before: #leaseReturned.
	script order: #leaseReturned before: #builderProbedAgain.
	script order: #secondProbeDone before: #firstRangeWritten.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			scope
				fork: [ :authority | ConformanceTemporaryFootprintTest buildAndLendWith: (authority allocationNamed: #growth) log: log ]
				under: (AllocationRequest into: region named: #growth).
			scope join ] ].
	self
		assert: #(#AccessSuspended #AccessSuspended #AccessSuspended #builder #AccessSuspended #b #AccessSuspended #builder #OwnershipError #OwnershipError #a true) asArray
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceTemporaryFootprintTest >> testDescendantTemporaryDescriptorsDieWithTheirLease [
	<conforms: 'F-34.3-137'>
	| region log |
	"§34.3 'allocation-lease consolidation not preserving descendant temporary descriptors';
	§4.23.6: a temporary descriptor becomes invalid no later than the return of its issuing lease
	and does not migrate to an ancestor when fresh-storage authority consolidates — the ancestor
	may establish new descriptors under its own live grant, §4.23.3 counting consolidated storage
	in (ADR-018 C.4, C.7). A builder holding a lease forks a descendant that allocates an
	Array of 4 under its own lease, describes two ranges of it (valid) and answers an Array, in its
	fresh storage, holding the buffer and both descriptors. After the descendant has settled the
	builder writes the consolidated buffer, finds both descriptors invalid, sees a borrow of one
	refused with InvalidFootprint before the fork's block runs, and describes the same buffer anew
	under its own lease: valid descriptors, one of which it lends to a worker that writes its
	range."
	region := OwnedRegion create.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceTemporaryFootprintTest consolidateDescriptorsWith: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self
		assert: #(true #consolidated true #InvalidFootprint true #worked) asArray
		equals: (self entriesOf: log)
]
