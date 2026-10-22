"Example 15 of spec §33.6: transactional recursive-construction failure discarding the
corresponding allocation graph (§4.22.9, §4.22.11, §20.1, §20.4; ADR-020 H.5, R.1-R.2; E-33.6-15,
the transactional half of the required pattern R-4.22.11-02).

TreeBuilder's recursive construction (§4.22.11, Example12RecursiveConstruction) run inside
Transaction atomic:, every level's callbacks closed children of their invoker's family, with a
descendant's failure that no level handles: the transaction aborts, and the region the tree was
built into holds nothing new — a failed child's allocations are discarded with it, and so are
descendant successes merged into a subsequently aborted child (§4.22.9). Its ordinary
counterpart, partial progress kept after a failure, is Example14PartialProgress.

Slice M6.0 committed this skeleton (ADR-020 A.7, R.2; the class name is a corpus choice): its test
skips until the transaction-compatible collections and their allocation leases exist (WS-F4.1,
WS-A10.2), and WS-C7.1 fills it, with its narrative in docs/programming-model/. While it skips it
keeps R-4.22.11-02 planned: tools/conformance_results.py makes the row passing again only once
every test it lists passes."
Class {
	#name : #Example15TransactionalRollback,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example15TransactionalRollback >> testAFailedDescendantAbortsTheTransactionAndItsGraph [
	"TreeBuilder inside Transaction atomic: with a descendant failure no level handles: the
	transaction aborts, and the region holds nothing new (ADR-020 R.1; WS-C7.1)."
	<conforms: 'E-33.6-15'>
	<conforms: 'R-4.22.11-02'>
	^ self skip: 'needs WS-F4.1, WS-A10.2 and WS-C7.1 (ADR-020 S)'
]
