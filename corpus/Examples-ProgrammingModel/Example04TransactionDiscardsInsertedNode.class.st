"Example 4 of spec §33.6: how the corresponding transactional operation rolls back (§20.1, §20.3,
§20.4, §20.8, §4.21.10, §4.22.9; ADR-020 D.4, H.2, H.5, I.6; E-33.6-04).

Example 3's insertion, inside Transaction atomic: and a transaction-compatible parallelCollect:.
The owner lends each of three callbacks one slot of its node and an allocation lease into its
region, in the operation's one plan:

	(1 to: 3)
		parallelCollect: [ :i :authority |
			Example04TransactionDiscardsInsertedNode
				insert: i into: parent allocating: (authority allocationNamed: #growth) log: log ]
		under: (BorrowRequest exclusiveEach: slots) , (AllocationRequest into: region named: #growth)

Callbacks 1 and 2 insert a node each and succeed. Callback 3 is example 3's child: it inserts its
node under its lease, logs the insertion, and signals an Error; its ensure: block logs its
cleanup. Inside a transaction every callback is a closed child transaction (§20.1): a member of
the operation's family, whose outcome the transaction establishes in logical order. A success
merges into the transaction — its writes, its allocations — and is published with it; a failure
discards the child's entire contribution (§20.4): its insertion into the lent slot, its log
writes, the writes of its cleanup, which ran during its in-scope unwinding before the discard, and
its node, allocated in its own storage (§4.21.10: 'child failure or cancellation discards that
child's allocations and mutations'). Its grants return after the discard (§4.16.5; ADR-020 I.6).

The two tests show the two outcomes:

- the failure crosses the transaction (testTheAbortTakesTheInsertedNodeWithIt): no handler inside
  the transaction recovers, so the transaction aborts (§20.8: 'If failure escapes the parent, the
  parent aborts all its tentative contributions'), and the owner's node is as it was before — no
  inserted node, not even the successful siblings', and no log entry. The CollectionFailure has no
  escape schema, so it reaches the handler outside as a TransactionFailure tagged with its class
  name (§19.8);
- the failure is handled in the parent transaction (testAHandledFailureDiscardsOnlyTheFailedChild):
  the handler receives the CollectionFailure naming input position 3, and already finds slot 3
  empty, since the child's contribution was discarded when its failure was established, before
  the operation delivered it (ADR-020 D.4); the transaction commits, and with it the successful
  siblings' nodes — the failed child's node is gone.

This is the contrast with example 3 (Example03FailureKeepsInsertedNode): there an ordinary child's
failure rolls nothing back — the node stays in the owner's graph, the log keeps #inserted and
#cleanedUp, and removing the node is the owner's choice after the join (§4.21.8, §5.1). Here the
transaction decides: what a failed child did is gone, cleanup included, whether or not the parent
recovers. In both the cleanup runs — here RuntimeDiagnostics checkpointTrace shows its note — and
the child's grants return before the outcome is delivered.

The failing callback is the last one: its established failure triggers the cancellation of the
unfinished siblings (§20.7), and every earlier one is established before it, so there is none to
cancel and the outcome is the same in every permitted schedule. See
docs/understand/programming-model/04-transaction-discards-inserted-node.md."
Class {
	#name : #Example04TransactionDiscardsInsertedNode,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #growing }
Example04TransactionDiscardsInsertedNode class >> grow: parent through: slots in: region log: log [
	"Insert a node into each slot of parent from a callback of its own, each holding its slot and
	an allocation lease into region; the last callback fails after its insertion."
	^ (1 to: parent slotCount)
		parallelCollect: [ :i :authority |
			Example04TransactionDiscardsInsertedNode
				insert: i
				into: parent
				allocating: (authority allocationNamed: #growth)
				log: log ]
		under: (BorrowRequest exclusiveEach: slots) , (AllocationRequest into: region named: #growth)
]

{ #category : #growing }
Example04TransactionDiscardsInsertedNode class >> insert: anInteger into: parent allocating: growth log: log [
	"Callback anInteger: allocate a node under growth and insert it into parent's slot anInteger,
	lent to this callback. The last callback is example 3's child: it logs its insertion and fails,
	its ensure: block logging its cleanup and noting it with a checkpoint arrival, which no
	rollback removes."
	anInteger < parent slotCount ifTrue: [
		growth allocateDuring: [
			parent childAt: anInteger put: (ExampleGraphNode payload: (#(#first #second) at: anInteger) slots: 0) ].
		^ anInteger ].
	[ growth allocateDuring: [ parent childAt: anInteger put: (ExampleGraphNode payload: #inserted slots: 0) ].
	  log at: 1 put: #inserted.
	  Error signal: 'the child fails after its insertion' ]
		ensure: [
			log at: 2 put: #cleanedUp.
			Checkpoint reach: #example04CleanedUp ]
]

{ #category : #fixtures }
Example04TransactionDiscardsInsertedNode >> parentIn: region [
	"The owner's node with three empty child slots, allocated in region before the transaction."
	^ region allocateDuring: [ ExampleGraphNode payload: #parent slots: 3 ]
]

{ #category : #fixtures }
Example04TransactionDiscardsInsertedNode >> slotsOf: parent in: region [
	"The registered one-slot ranges of parent's three child slots, one to lend to each callback."
	^ region registerDisjointRanges: ((1 to: 3) collect: [ :i | { parent. i. 1 } ])
]

{ #category : #examples }
Example04TransactionDiscardsInsertedNode >> testTheAbortTakesTheInsertedNodeWithIt [
	<conforms: 'E-33.6-04'>
	| region parent slots log failure |
	region := OwnedRegion create.
	parent := self parentIn: region.
	slots := self slotsOf: parent in: region.
	log := SharedStorage size: 2 initial: nil.
	failure := [ Transaction atomic: [
			Example04TransactionDiscardsInsertedNode grow: parent through: slots in: region log: log ] ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	"No handler inside the transaction recovered: the CollectionFailure aborted it and crossed its
	boundary descriptively, tagged with its class name."
	self assert: #CollectionFailure equals: failure tag.
	self assert: failure isDescriptive.
	"The abort discarded every tentative contribution: no inserted node — the successful siblings'
	neither — and no log entry. The failed child's cleanup ran all the same."
	self assert: #(#parent) asArray equals: parent payloads.
	self assert: #(nil nil) asArray equals: (ExampleFault cells: log).
	self assert: (RuntimeDiagnostics checkpointTrace includes: #example04CleanedUp)
]

{ #category : #examples }
Example04TransactionDiscardsInsertedNode >> testAHandledFailureDiscardsOnlyTheFailedChild [
	<conforms: 'E-33.6-04'>
	| region parent slots log outcome |
	region := OwnedRegion create.
	parent := self parentIn: region.
	slots := self slotsOf: parent in: region.
	log := SharedStorage size: 2 initial: nil.
	outcome := Transaction atomic: [
		[ Example04TransactionDiscardsInsertedNode grow: parent through: slots in: region log: log.
		  #noFailure ]
			on: CollectionFailure
			do: [ :failure |
				failure return: {
					failure positions asArray.
					failure failures first messageText.
					parent payloads } ] ].
	"The handler in the parent transaction received the failure of input position 3, and found the
	failed child's node already gone: its contribution was discarded at its establishment."
	self assert: #(3) asArray equals: (outcome at: 1).
	self assert: 'the child fails after its insertion' equals: (outcome at: 2).
	self assert: #(#parent #first #second) asArray equals: (outcome at: 3).
	"The transaction committed the successful siblings' nodes. Of the failed child nothing is left
	— its node, its log entries, its cleanup's write —, though its cleanup ran."
	self assert: #(#parent #first #second) asArray equals: parent payloads.
	self assert: (parent childAt: 3) isNil.
	self assert: #(nil nil) asArray equals: (ExampleFault cells: log).
	self assert: (RuntimeDiagnostics checkpointTrace includes: #example04CleanedUp)
]
