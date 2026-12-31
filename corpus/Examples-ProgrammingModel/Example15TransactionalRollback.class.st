"Example 15 of spec §33.6: transactional recursive-construction failure discarding the
corresponding allocation graph (§4.22.9, §4.22.11, §20.1, §20.3, §20.4, §20.8; ADR-020 D.4, H.5,
H.6; E-33.6-15, the transactional half of the required pattern R-4.22.11-02).

TreeBuilder's recursive construction (§4.22.11, Example12RecursiveConstruction) inside
Transaction atomic:. The owner selects its region and builds there, the result installed into a
holder node the region held before the transaction:

	Transaction atomic: [
		region allocateDuring: [
			holder childAt: 1 put: (Example15TransactionalRollback build: plan) ] ]

Inside a transaction every callback of a transaction-compatible parallelCollect: is a closed
child transaction (§20.1), and a callback's own parallelCollect: makes it the parent of a nested
family (ADR-020 H.6): each level's callbacks are closed children of their invoker. No allocation
plan is written: each callback allocates under its default allocation lease, transaction-local
like every grant of the transaction (ADR-020 H.2, H.5). An established success merges into its
invoker — its writes, and its allocations, whose storage is relabelled into the invoker's —; an
established failure discards the callback's whole contribution (§20.4), and nothing a child did
is published before the outer commit.

The plan is #root with #a (#a1, #a2) and #b (#b1, #b2 (#b21, #b22)). build: is TreeBuilder class
>> build: with two statements added for the example: every builder notes its node once its
children are built (a checkpoint arrival, which no rollback removes), and the builder of #b2 then
signals an Error. No level handles it:

- #b2's builder fails after #b21 and #b22 were built, established and merged into it: its failure,
  established in #b's family, discards #b2's own allocations with it, and with them the
  descendant successes merged into a child that aborted afterwards (§4.22.9: 'failure or
  cancellation discards that child's allocations and mutations'; 'descendant successes merged
  into a subsequently aborted child are also discarded');
- #b's collection fails, and so does #b's builder: its failure discards #b's node and #b1's,
  merged into #b before;
- the root's collection fails, the root builder with it, and the CollectionFailure crosses the
  transaction: the transaction aborts (§20.8), discarding #a's subtree, merged into it; the
  holder's slot is never written. A CollectionFailure has no escape schema, so the handler
  outside receives a TransactionFailure tagged #CollectionFailure (§19.8).

Afterwards the region holds nothing new. Seven builders had built their nodes — every one but the
root's and #b's, whose collections failed; the notes say so — and none of the nodes survived: the
holder is as it was, and a collection of the heap finds nothing that refers into the discarded
storage. Its ordinary counterpart is Example14PartialProgress, where a failed builder's installed
nodes stay (§4.22.8).

The second test is the same construction into another region of the owner through an explicit
root lease and explicit descendant requests (build:allocating:, TreeBuilder class >>
build:allocating: with the same two statements). Inside a transaction the owner holds an explicit
lease only through an operation's plan — a task scope is refused there (§10.6) —, so a
one-position parallelCollect: under AllocationRequest into: region named: #growth grants the root
builder its lease, a transaction-local one, and every builder gives its callbacks descendant leases
of their own (AllocationRequest fromLease:named:). The rollback is the same, and every lease of the
construction has returned.

The failing builder is the last of its collection, and its parent the last of the root's: an
established failure triggers the cancellation of the unfinished siblings (§20.7), and every
earlier one is established before it, so none is cancelled and the seven builders build their
nodes in every permitted schedule. See
docs/understand/programming-model/15-transactional-rollback.md."
Class {
	#name : #Example15TransactionalRollback,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #building }
Example15TransactionalRollback class >> plan [
	"#root with #a (#a1, #a2) and #b (#b1, #b2 (#b21, #b22)): nine nodes."
	^ ExampleTreePlan payload: #root children: {
		ExampleTreePlan payload: #a children: { ExampleTreePlan leaf: #a1. ExampleTreePlan leaf: #a2 }.
		ExampleTreePlan payload: #b children: {
			ExampleTreePlan leaf: #b1.
			ExampleTreePlan payload: #b2 children: { ExampleTreePlan leaf: #b21. ExampleTreePlan leaf: #b22 } } }
]

{ #category : #building }
Example15TransactionalRollback class >> failingPayload [
	"The payload whose builder fails once its own subtree has been built."
	^ #b2
]

{ #category : #building }
Example15TransactionalRollback class >> built: plan [
	"The builder of plan has built its node and its subtree: note it, and fail when plan's payload
	is the failing one. The note is a checkpoint arrival (RuntimeDiagnostics checkpointTrace),
	recorded at once and never rolled back."
	Checkpoint reach: ('example15Built ' , plan payload) asSymbol.
	plan payload == self failingPayload ifTrue: [
		Error signal: 'the builder of #' , plan payload , ' fails after building its subtree' ]
]

{ #category : #building }
Example15TransactionalRollback class >> build: plan [
	"TreeBuilder class >> build: and the example's note and failure (built:): the node of plan and
	its subtree, the children built in parallel callbacks under their default allocation leases,
	in the caller's selected allocation domain."
	| node |
	node := ExampleTreeNode new.
	node payload: plan payload.
	node children: (plan children parallelCollect: [ :childPlan | Example15TransactionalRollback build: childPlan ]).
	self built: plan.
	^ node
]

{ #category : #building }
Example15TransactionalRollback class >> build: plan allocating: growth [
	"TreeBuilder class >> build:allocating: and the example's note and failure (built:): every
	object allocated under the allocation lease growth, the children in parallel callbacks each
	holding a descendant lease of its own."
	^ growth allocateDuring: [
		| node children |
		node := ExampleTreeNode new.
		node payload: plan payload.
		children := plan children
			parallelCollect: [ :childPlan :authority |
				Example15TransactionalRollback build: childPlan allocating: (authority allocationNamed: #growth) ]
			under: (AllocationRequest fromLease: growth named: #growth).
		node children: children.
		self built: plan.
		node ]
]

{ #category : #observing }
Example15TransactionalRollback >> builtPayloads [
	"The payloads whose builders noted their node during the test, as a Set (a builder re-executed
	in another schedule notes twice)."
	| prefix |
	prefix := 'example15Built '.
	^ ((RuntimeDiagnostics checkpointTrace select: [ :each | each beginsWith: prefix ])
		collect: [ :each | (each copyFrom: prefix size + 1 to: each size) asSymbol ]) asSet
]

{ #category : #observing }
Example15TransactionalRollback >> assertNothingSurvived: failure [
	"The checks both tests share: the failure crossed the transaction, the seven builders whose
	collections did not fail had built their nodes, and no grant of the construction is left."
	| built |
	self assert: #CollectionFailure equals: failure tag.
	self assert: failure isDescriptive.
	built := self builtPayloads.
	self assert: 7 equals: built size.
	self assert: (#(#a1 #a2 #a #b1 #b21 #b22 #b2) allSatisfy: [ :each | built includes: each ]).
	self assert: 0 equals: (RuntimeDiagnostics leases count: [ :lease | (lease at: 2) == #transactionLocal ])
]

{ #category : #examples }
Example15TransactionalRollback >> testAFailedDescendantAbortsTheTransactionAndItsGraph [
	<conforms: 'E-33.6-15'>
	<conforms: 'R-4.22.11-02'>
	| region holder failure |
	region := OwnedRegion create.
	holder := region allocateDuring: [ ExampleGraphNode payload: #holder slots: 1 ].
	failure := [ Transaction atomic: [
			region allocateDuring: [
				holder childAt: 1 put: (Example15TransactionalRollback build: Example15TransactionalRollback plan) ] ] ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	"No level handled #b2's failure: it crossed the transaction, which aborted, after seven builders
	had built their nodes — #b2's, those merged into #b2 and #b, and #a's subtree."
	self assertNothingSurvived: failure.
	"The region holds nothing new: the holder is as it was, and a collection finds nothing that
	refers into the discarded storage."
	self assert: #(#holder) asArray equals: holder payloads.
	RuntimeDiagnostics collectGarbage.
	self assert: #(#holder) asArray equals: holder payloads.
	self assert: #CollectionFailure equals: failure tag
]

{ #category : #examples }
Example15TransactionalRollback >> testAFailedDescendantAbortsTheConstructionIntoAnotherRegion [
	<conforms: 'E-33.6-15'>
	<conforms: 'R-4.22.11-02'>
	| region leases failure |
	region := OwnedRegion create.
	leases := RuntimeDiagnostics ledgerCounts at: 11.
	failure := [ Transaction atomic: [
			#(1)
				parallelCollect: [ :i :authority |
					Example15TransactionalRollback
						build: Example15TransactionalRollback plan
						allocating: (authority allocationNamed: #growth) ]
				under: (AllocationRequest into: region named: #growth) ] ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	"The same rollback, through the explicit leases: the root builder's and its descendants'."
	self assertNothingSurvived: failure.
	"Every explicit lease of the construction has returned."
	self assert: leases equals: (RuntimeDiagnostics ledgerCounts at: 11)
]
