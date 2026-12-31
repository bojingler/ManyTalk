"Example 23 of spec §33.6 and the required example of §4.23.9 (pattern R-4.23.9-01):
partitioned initialization of an ancestor-created indexed object through temporary fresh-storage
footprints (§4.23.1–4.23.6, §4.23.9; ADR-018 C.7, B.4 step 4, B.7).

A builder holding an allocation lease performs the five steps of §4.23.1: it allocates an
indexed object — a buffer — under its lease; establishes temporary disjoint ranges over it,
all or none (AllocationLease >> temporaryDisjointRangesOf:specifications:, a corpus choice for
§4.23.4's operation; { first. count } pairs, 1-based); lends range i to callback i of a parallel
collection (BorrowRequest exclusiveEach:, a disjoint plan validated whole before any callback
begins, §4.16.3); settles the callbacks and regains the complete buffer; and continues to use it
or returns it. Destination ownership never changes. The descriptors grant nothing by possession
and die with the lease that issued them: once the builder's lease has returned they are invalid
(§4.23.6), and they never migrate to an ancestor.

copy:in:allocating: is §4.23.9's required example in corpus form:

	growth allocateDuring: [
		| buffer ranges |
		buffer := Array new: input size.
		ranges := growth temporaryDisjointRangesOf: buffer specifications: specifications.
		partitions
			parallelDo: [ :partition :authority |
				partition first to: partition last do: [ :index | buffer at: index put: (input at: index) ] ]
			under: (BorrowRequest exclusiveEach: ranges).
		buffer ]

The specification writes parallelDo:snapshotting: #(buffer input) borrowingDisjoint: ranges; with
ADR-012 buffer and input are assign-once bindings, copied without a plan, so the one under: plan
is the disjoint borrow (manytalk lint rewrites the illustrative form). Each partition, an
Interval, corresponds to one range — specifications are its { first. size } pairs — and is the
input of one callback with its own logical process; capturing buffer copies its reference only,
and the accepted borrow authorizes the callback's range (ADR-018 B.4 step 4: every access to the
buffer is decided per slot while ranges are lent); input must satisfy its own boundary rules — a
value or a read-only literal crosses into every callback. All range borrows return before the
builder resumes access to the complete buffer. copy:in:allocating:intruder: is the same with one
callback writing one index beyond its partition: that write is refused with OwnershipError —
the slot is lent to another callback — while the others complete (§4.23.5, §4.23.9: 'The corpus
must also demonstrate rejection of an out-of-range access by one callback'). See
docs/understand/programming-model/23-partitioned-initialization.md."
Class {
	#name : #Example23PartitionedInitialization,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #patterns }
Example23PartitionedInitialization class >> copy: input in: partitions allocating: growth [
	"§4.23.9: a buffer allocated under growth and filled from input in parallel, partition i by
	callback i through the temporary footprint of its range; answers the complete buffer."
	^ growth allocateDuring: [
		| buffer ranges |
		buffer := Array new: input size.
		ranges := growth
			temporaryDisjointRangesOf: buffer
			specifications: (partitions collect: [ :partition | Array with: partition first with: partition size ]).
		partitions
			parallelDo: [ :partition :authority |
				partition first to: partition last do: [ :index | buffer at: index put: (input at: index) ] ]
			under: (BorrowRequest exclusiveEach: ranges).
		buffer ]
]

{ #category : #patterns }
Example23PartitionedInitialization class >> copy: input in: partitions allocating: growth intruder: probe [
	"copy:in:allocating: with callback 1 also writing the index after its partition's last, which
	is lent to callback 2; the refusal (or #ok) goes to probe's cell 1."
	^ growth allocateDuring: [
		| buffer ranges |
		buffer := Array new: input size.
		ranges := growth
			temporaryDisjointRangesOf: buffer
			specifications: (partitions collect: [ :partition | Array with: partition first with: partition size ]).
		partitions
			parallelDo: [ :partition :authority |
				partition first = 1 ifTrue: [
					probe at: 1 put: (ExampleFault of: [ buffer at: partition last + 1 put: #intruder ]) ].
				partition first to: partition last do: [ :index | buffer at: index put: (input at: index) ] ]
			under: (BorrowRequest exclusiveEach: ranges).
		buffer ]
]

{ #category : #examples }
Example23PartitionedInitialization >> testPartitionedInitializationThroughTemporaryFootprints [
	<conforms: 'E-33.6-23'>
	| region log handed |
	region := OwnedRegion create.
	log := SharedStorage size: 4 initial: nil.
	handed := TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority |
				| growth buffer ranges |
				growth := authority allocationNamed: #growth.
				"1. An indexed object allocated under the lease: fresh storage of the owner's region."
				buffer := growth allocateDuring: [ Array new: 8 ].
				"2. Temporary disjoint ranges over it, all or none; they lend nothing yet."
				ranges := growth temporaryDisjointRangesOf: buffer specifications: #(#(1 4) #(5 4)).
				log at: 1 put: (ranges allSatisfy: [ :each | each isTemporary and: [ each isValid ] ]).
				"3. Range i lent to callback i, which initializes its partition."
				#(1 5)
					parallelDo: [ :first | first to: first + 3 do: [ :index | buffer at: index put: index * 10 ] ]
					under: (BorrowRequest exclusiveEach: ranges).
				"4. Every range has returned: the builder reads the complete buffer."
				log at: 2 put: buffer = #(10 20 30 40 50 60 70 80) asArray.
				log at: 3 put: (ranges allSatisfy: [ :each | each isValid ]).
				"5. It returns the buffer, with the descriptors, as its result."
				growth allocateDuring: [ Array with: buffer with: ranges first with: ranges last ] ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		builder value ].
	self assert: #(true true true nil) asArray equals: (ExampleFault cells: log).
	"The buffer belongs to the owner's region; the descriptors died with the builder's lease."
	self assert: #(10 20 30 40 50 60 70 80) asArray equals: (handed at: 1).
	(handed at: 1) at: 1 put: 0.
	self deny: (handed at: 2) isValid.
	self deny: (handed at: 3) isValid
]

{ #category : #examples }
Example23PartitionedInitialization >> testTheRequiredPartitionedInitializationExample [
	<conforms: 'R-4.23.9-01'>
	| region input partitions probe copies |
	region := OwnedRegion create.
	input := #(#a #b #c #d #e #f #g #h #i #j).
	"Intervals are values; the Array holding them is made read-only, so it crosses into the
	builders like the literal input (Array >> asReadOnlyCopy)."
	partitions := { 1 to: 3. 4 to: 6. 7 to: 10 } asReadOnlyCopy.
	probe := SharedStorage size: 1 initial: nil.
	copies := TaskScope run: [ :scope |
		| plain intruded |
		plain := scope
			fork: [ :authority | Example23PartitionedInitialization copy: input in: partitions allocating: (authority allocationNamed: #growth) ]
			under: (AllocationRequest into: region named: #growth).
		intruded := scope
			fork: [ :authority |
				Example23PartitionedInitialization
					copy: input
					in: partitions
					allocating: (authority allocationNamed: #growth)
					intruder: probe ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		Array with: plain value with: intruded value ].
	"The buffer equals the input, built range by range by distinct callbacks."
	self assert: input asArray equals: (copies at: 1).
	"Callback 1's write one index beyond its range was refused — the slot is lent to callback 2 —
	and every callback completed: the buffer equals the input again."
	self assert: #OwnershipError equals: (probe at: 1).
	self assert: input asArray equals: (copies at: 2)
]
