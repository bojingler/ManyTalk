"The transactional rows of delegated and recursive allocation (spec §4.21.10, §4.22.9, §4.23.8,
§19.5, §20.4; ADR-020 B.1, D.4, E.3, F.2, H.5, H.6, I.4, I.6, R.1): a failed child's delegated
allocations and the references it installed discarded while a sibling's survive (F-34.3-102); a
failed child unable to export a reference to its discarded allocation (F-34.3-103); a
transaction-local allocation exclusion coordinating an external borrow (F-34.3-105, order
allocationExclusionCoordinates; its construction refused for its independent reason, §4.21.2, the
owner's decision of 2026-10-22, ADR-020 R.2); temporary footprints invalid once their lease returns and across
a retry (F-34.3-135, order temporaryFootprintsAcrossRetry); a descendant's failure discarding its
allocations and the contributions its own descendants merged into it (F-34.3-168); and a parent's
retry discarding the tentative recursive graph (F-34.3-169, order retryDiscardsRecursiveGraph).
The recursive rows build with ConformanceTreeBuilder; the failures carry
ConformanceAllocationFailure.

Written by WS-D6's round 1 for the slices of ADR-020 S they name: WS-F4.1 (transaction-compatible
collections and their members' allocations, H.5, H.6; F-34.3-168 and F-34.3-169, running since
WS-F4.1), with WS-A10.2 where a plan's grants or an explicit allocation lease are inside the
transaction (F-34.3-102, F-34.3-105, F-34.3-135, running since WS-A10.2) and WS-X2.1 for the
member's export (F-34.3-103, running since WS-X2.1)."
Class {
	#name : #ConformanceTransactionalAllocationTest,
	#superclass : #ConformanceAllocationCase,
	#category : 'Conformance-Allocation'
}

{ #category : #notes }
ConformanceTransactionalAllocationTest class >> note: aString [
	"Arrive at the checkpoint named aString: a note that survives every rollback."
	Checkpoint reach: aString asSymbol
]

{ #category : #callbacks }
ConformanceTransactionalAllocationTest class >> grow: slots at: anInteger allocating: growth failing: aBoolean [
	"F-34.3-102's callback, holding slot anInteger of the parent's graph and the allocation lease
	growth: it allocates a node with two children under growth, installs the node into its slot
	and, when aBoolean, fails after the installation."
	| node |
	node := growth allocateDuring: [
		ConformanceGraphNode payload: (aBoolean ifTrue: [ #failed ] ifFalse: [ #kept ]) children: 2 ].
	slots at: anInteger put: node.
	aBoolean ifTrue: [ Error signal: 'the child fails after installing its node' ].
	^ #installed
]

{ #category : #callbacks }
ConformanceTransactionalAllocationTest class >> failCarryingFreshNode [
	"F-34.3-103's callback: allocate a node under its default allocation lease — a delegated
	allocation in its own storage — and fail carrying it as the #survivingReference of a
	ConformanceAllocationFailure, beside the payload 7."
	(ConformanceAllocationFailure payload: 7 reference: (ConformanceGraphNode payload: #fresh))
		signal: 'the child fails carrying its node'
]

{ #category : #tasks }
ConformanceTransactionalAllocationTest class >> allocateInto: aDescriptor tag: aString log: aLog [
	"F-34.3-105's transaction, in a task — role 'parent<aString>' — that holds the shared region but
	does not manage it: one member would hold an allocation lease into the region and allocate a
	node under it, noting #memberAllocated<aString>. The plan is refused at the operation's
	admission, before any member starts: a shared region is no eligible destination (§4.21.2) —
	OwnershipError, at once and before effect, nothing allocated. The transaction handles the
	refusal, notes #refused<aString>, waits for the manager's borrow (#managerLent<aString>) and
	commits, unaffected. The task logs the refusal's class name, whether its reason is §4.21.2's,
	and the transaction's answer."
	| outcome |
	Processor activeProcess name: 'parent' , aString.
	outcome := Transaction atomic: [
		| refusal |
		refusal := [
			#(1)
				parallelDo: [ :i :authority |
					(authority allocationNamed: #growth) allocateDuring: [ ConformanceGraphNode payload: #member ].
					ConformanceTransactionalAllocationTest note: 'memberAllocated' , aString ]
				under: (AllocationRequest into: aDescriptor named: #growth).
			#(#none false) ]
				on: OwnershipError
				do: [ :e | e return: { e class name asSymbol. e messageText includesSubstring: 'eligible destination' } ].
		ConformanceTransactionalAllocationTest note: 'refused' , aString.
		Checkpoint await: ('managerLent' , aString) asSymbol.
		refusal , #(#committed) ].
	outcome do: [ :each | ConformanceAllocationCase logEntry: each in: aLog ].
	^ outcome last
]

{ #category : #callbacks }
ConformanceTransactionalAllocationTest class >> lendTemporaryRangesOf: growth trigger: aTrigger [
	"F-34.3-135's member, holding the allocation lease growth: it notes how many temporary
	footprints are live, allocates an Array of 2 under growth, describes its slots as temporary
	footprints (§4.23.4) — over the transaction's own lease, as §4.23.8 confines them (D35,
	question 8) —, lends one to each of two nested members of its own, which write their slot,
	notes the live count again and arrives at #rangesLent135, where the script holds it while the
	test writes aTrigger; released, it reads aTrigger (R.5's trigger) and answers the descriptors."
	| buffer ranges |
	Processor activeProcess name: 'member135'.
	ConformanceTransactionalAllocationTest note: 'temporariesAtStart135 ' , (RuntimeDiagnostics ledgerCounts at: 15) printString.
	buffer := growth allocateDuring: [ Array new: 2 ].
	ranges := growth temporaryDisjointRangesOf: buffer specifications: #(#(1 1) #(2 1)).
	#(1 2) parallelDo: [ :j | buffer at: j put: j ] under: (BorrowRequest exclusiveEach: ranges).
	ConformanceTransactionalAllocationTest note: 'temporariesLent135 ' , (RuntimeDiagnostics ledgerCounts at: 15) printString.
	Checkpoint reach: #rangesLent135.
	aTrigger at: 1.
	^ ranges
]

{ #category : #tasks }
ConformanceTransactionalAllocationTest class >> temporaryRangesIn: aRole trigger: aTrigger log: aLog [
	"F-34.3-135's task (role aRole): it creates the region its member's lease allocates into, notes
	the live temporary footprints, and inside Transaction atomic: reads aTrigger and runs one
	member under AllocationRequest into: the region; after the operation — the member's lease
	returned at its establishment (ADR-020 I.6) — the transaction answers whether each of the
	member's descriptors is still valid, and the task logs the answers."
	| region outcome |
	Processor activeProcess name: aRole.
	region := OwnedRegion create.
	ConformanceTransactionalAllocationTest note: 'baseline135 ' , (RuntimeDiagnostics ledgerCounts at: 15) printString.
	outcome := Transaction atomic: [
		| ranges |
		ConformanceTransactionalAllocationTest note: #attempt135.
		aTrigger at: 1.
		ranges := (#(1)
			parallelCollect: [ :i :authority |
				ConformanceTransactionalAllocationTest lendTemporaryRangesOf: (authority allocationNamed: #growth) trigger: aTrigger ]
			under: (AllocationRequest into: region named: #growth)) first.
		(ranges collect: [ :each | each isValid ]) asArray ].
	outcome do: [ :each | ConformanceAllocationCase logEntry: each in: aLog ].
	^ #done
]

{ #category : #tasks }
ConformanceTransactionalAllocationTest class >> buildTreeIn: aRole conflict: aConflict out: anOut counter: aCounter log: aLog [
	"F-34.3-169's task (role aRole): it creates a region, and inside Transaction atomic: — which
	reads aConflict and writes anOut, a writing commit, validated — builds a tree into it with
	ConformanceTreeBuilder; it logs, after the commit, the identity hashes of the committed tree's
	nodes."
	| region tree |
	Processor activeProcess name: aRole.
	region := OwnedRegion create.
	tree := Transaction atomic: [
		ConformanceTransactionalAllocationTest note: #attempt169.
		aConflict at: 1.
		anOut at: 1 put: #written.
		region allocateDuring: [ ConformanceTreeBuilder build: self treePlan counting: aCounter failing: nil ] ].
	(ConformanceTreeBuilder hashesOf: tree) do: [ :each | ConformanceAllocationCase logEntry: each in: aLog ].
	^ #done
]

{ #category : #fixtures }
ConformanceTransactionalAllocationTest class >> treePlan [
	"The plan of the recursive rows: a root with three children, the second with two of its own,
	one of which, #g, has two more — a grandchild whose own children succeed."
	^ #(#root #(
		#(#a #(#(#a1 #()) #(#a2 #())))
		#(#b #(#(#b1 #()) #(#g #(#(#g1 #()) #(#g2 #())))))
		#(#c #())))
]

{ #category : #notes }
ConformanceTransactionalAllocationTest >> trace [
	"The checkpoint names passed since the test began or its script was installed, in pass order."
	^ RuntimeDiagnostics checkpointTrace
]

{ #category : #notes }
ConformanceTransactionalAllocationTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed, by any process."
	^ self trace count: [ :each | each == aSymbol ]
]

{ #category : #notes }
ConformanceTransactionalAllocationTest >> notesBeginningWith: aString [
	"The passed checkpoint names that begin with aString, in pass order, as an Array."
	^ (self trace select: [ :each | each beginsWith: aString ]) asArray
]

{ #category : #notes }
ConformanceTransactionalAllocationTest >> indexOf: aSymbol occurrence: anInteger [
	"The position in the trace of the anInteger-th pass of aSymbol, or 0."
	| var seen |
	seen := 0.
	self trace doWithIndex: [ :each :index |
		each == aSymbol ifTrue: [
			seen := seen + 1.
			seen = anInteger ifTrue: [ ^ index ] ] ].
	^ 0
]

{ #category : #notes }
ConformanceTransactionalAllocationTest >> nodeHashesNotedFrom: start to: stop [
	"The identity hashes the builder's 'node <payload> <hash>' notes record between the trace
	positions start and stop, as Strings."
	| result |
	result := OrderedCollection new.
	self trace doWithIndex: [ :each :index |
		((index between: start and: stop) and: [ each beginsWith: 'node ' ])
			ifTrue: [ result add: (each substrings: ' ') last ] ].
	^ result asArray
]

{ #category : #tests }
ConformanceTransactionalAllocationTest >> testAFailedChildsDelegatedAllocationsAreDiscarded [
	<conforms: 'F-34.3-102'>
	| region parent slots earlier footprints plan outcome |
	"§34.3 'child transaction failure discarding delegated allocations and installed references'
	(§4.21.10: 'child failure or cancellation discards that child's allocations and mutations';
	§20.4; ADR-020 D.4, H.5): inside Transaction atomic: two callbacks each hold a lent slot of the
	parent's graph and an allocation lease into the parent's region (AllocationRequest into: region
	named: #growth); each allocates a node with two children under its lease and installs it into
	its slot; the second then fails. Its failure, established, discards the node — a walk of the
	graph finds no #failed node — and the reference it installed — its slot holds its earlier node
	again —, while the first child's installed node survives; the parent's handler commits."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 2.
	slots := parent children.
	earlier := region allocateDuring: [ ConformanceGraphNode payload: #earlier ].
	slots at: 2 put: earlier.
	footprints := region registerDisjointRanges: { { slots. 1. 1 }. { slots. 2. 1 } }.
	plan := (BorrowRequest exclusiveEach: footprints) , (AllocationRequest into: region named: #growth).
	outcome := Transaction atomic: [
		[ (1 to: 2)
				parallelDo: [ :i :authority |
					ConformanceTransactionalAllocationTest grow: slots at: i allocating: (authority allocationNamed: #growth) failing: i = 2 ]
				under: plan.
		  #noFailure ]
			on: CollectionFailure
			do: [ :failure | failure return: failure positions asArray ] ].
	self assert: #(2) asArray equals: outcome.
	self assert: (slots at: 2) == earlier.
	self assert: #kept equals: (slots at: 1) payload.
	self assert: #(#parent #kept 1 2 #earlier) asArray equals: (ConformanceTreeBuilder payloadsOf: parent).
	self deny: ((ConformanceTreeBuilder payloadsOf: parent) includes: #failed)
]

{ #category : #tests }
ConformanceTransactionalAllocationTest >> testAFailedChildCannotExportItsDelegatedAllocation [
	<conforms: 'F-34.3-103'>
	| description |
	"§34.3 'failure export rejecting references to discarded delegated allocations' (§4.21.10: 'A
	failed child cannot export a reference to one of its discarded delegated allocations.
	Ownership by the destination domain does not make a tentative allocation survive rollback';
	§19.5, §19.11.6; ADR-020 F.2): inside Transaction atomic: a callback allocates a node — a
	delegated allocation under its default allocation lease — and fails carrying it as a
	#survivingReference beside the payload 7. Its abort boundary refuses the reference into its own
	discarded storage: the aggregate's description omits that field and keeps its other fields —
	the payload and the message text."
	description := Transaction atomic: [
		[ #(1) parallelCollect: [ :i | ConformanceTransactionalAllocationTest failCarryingFreshNode ].
		  nil ]
			on: CollectionFailure
			do: [ :failure | failure return: (failure failures at: 1) ] ].
	self assert: description isOmitted.
	self assert: #absent equals: (description fieldAt: #reference ifAbsent: [ #absent ]).
	self assert: 7 equals: (description fieldAt: #payload ifAbsent: [ nil ]).
	self assert: 'the child fails carrying its node' equals: description messageText
]

{ #category : #tests }
ConformanceTransactionalAllocationTest >> testALocalAllocationExclusionCoordinates [
	<conforms: 'F-34.3-105'>
	| shared descriptor log script var fault |
	"§34.3 'transaction-local allocation conflicts receiving transparent external coordination'
	(§4.21.10: 'Transaction-local allocation exclusions follow §§4.16.6–4.16.7'; §4.21.2; ADR-020
	H.5, R.2), order allocationExclusionCoordinates. The row's construction is not authorized —
	§4.21.2: 'Shared regions, transfer escrow, and runtime-protected regions are not eligible under
	this protocol' —, so the owner decided (2026-10-22): 'resume with F-34.3-084 and 105 unchanged,
	but conduct on the assertation that they must result in an error'. The construction is kept:
	inside the transaction of a task that holds a shared region but does not manage it, a member's
	AllocationRequest into: the region. It results in the refusal the specification gives at its
	first unauthorized step, the plan's acceptance: OwnershipError naming §4.21.2, signalled at once
	and before effect — never a wait or a coordination —, its reason the destination's
	ineligibility and not a transaction-local grant; no member starts and nothing is allocated, the
	transaction handles the refusal and commits. Nothing then excludes the region's manager — the
	test process — outside the transaction: its whole-region exclusive borrow for a fork of its own
	is accepted at once, while the task's transaction is still open, and the fork runs."
	Processor activeProcess name: 'manager105'.
	shared := SharedRegion create.
	descriptor := shared descriptor.
	log := self newLog.
	script := ScheduleScript named: #allocationExclusionCoordinates.
	script checkpoint: #refused105 for: 'parent105'.
	script checkpoint: #managerLends105 for: 'manager105'.
	script order: #refused105 before: #managerLends105.
	self runSchedule: script during: [
		| holder |
		holder := Task execute: [ ConformanceTransactionalAllocationTest allocateInto: descriptor tag: '105' log: log ].
		Checkpoint reach: #managerLends105.
		fault := ConformanceAllocationCase faultOf: [
			TaskScope run: [ :scope |
				scope
					fork: [ ConformanceTransactionalAllocationTest note: 'forkRan105' ]
					under: (BorrowRequest exclusive: shared control wholeRegionFootprint).
				scope join ] ].
		ConformanceTransactionalAllocationTest note: 'managerLent105'.
		self assert: #committed equals: holder observation value ].
	self assert: #ok equals: fault.
	self assert: #(#OwnershipError true #committed) asArray equals: (self entriesOf: log).
	self assert: 0 equals: (self arrivalsAt: #memberAllocated105).
	self assert: (self indexOf: #refused105 occurrence: 1) < (self indexOf: #forkRan105 occurrence: 1).
	self assert: (self indexOf: #forkRan105 occurrence: 1) < (self indexOf: #managerLent105 occurrence: 1)
]

{ #category : #tests }
ConformanceTransactionalAllocationTest >> testTemporaryFootprintsDieWithTheirLeaseAndTheRetry [
	<conforms: 'F-34.3-135'>
	<conforms: 'F-34.3-626'>
	| trigger log script baseline |
	"§34.3 'temporary footprints invalidated on lease return and transaction retry' (§4.23.6, §4.23.8:
	'child or parent rollback invalidates affected temporary descriptors'; ADR-020 H.5, I.6; D35,
	question 8), order temporaryFootprintsAcrossRetry: a member creates temporary footprints over
	its fresh Array — under its own transaction-local lease — and lends them to its nested members.
	Held after that, it reads the trigger the test wrote meanwhile and the transaction retries
	(#familyDoomed). The first attempt's descriptors are unreachable after the retry, so what is
	observed of them is the runtime's count: the second attempt's member starts with as many live
	temporary footprints as before the transaction, both attempts having had two more while they
	lent. In the second attempt, after the member's establishment returned its lease, its
	descriptors answer invalid."
	trigger := self newFlag.
	log := self newLog.
	script := ScheduleScript named: #temporaryFootprintsAcrossRetry.
	script checkpoint: #rangesLent135 for: 'member135' occurrence: 1.
	script checkpoint: #triggerWritten135.
	script order: #triggerWritten135 before: #rangesLent135.
	script checkpoint: #familyDoomed for: 'member135' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceTransactionalAllocationTest temporaryRangesIn: 'parent135' trigger: trigger log: log ].
		Checkpoint await: #rangesLent135.
		trigger at: 1 put: 1.
		Checkpoint reach: #triggerWritten135.
		self assert: #done equals: task observation value ].
	self assert: { false. false } equals: (self entriesOf: log).
	self assert: 2 equals: (self arrivalsAt: #attempt135).
	baseline := ((self notesBeginningWith: 'baseline135 ') first substrings: ' ') last asNumber.
	self
		assert: { baseline. baseline }
		equals: ((self notesBeginningWith: 'temporariesAtStart135 ') collect: [ :each | (each substrings: ' ') last asNumber ]) asArray.
	self
		assert: { baseline + 2. baseline + 2 }
		equals: ((self notesBeginningWith: 'temporariesLent135 ') collect: [ :each | (each substrings: ' ') last asNumber ]) asArray
]

{ #category : #tests }
ConformanceTransactionalAllocationTest >> testADescendantFailureDiscardsItsSubtree [
	<conforms: 'F-34.3-168'>
	| region counter tree hashes failedHashes |
	"§34.3 'transactional descendant failure discarding its allocations and accepted descendant
	contributions' (§4.22.9: 'descendant successes merged into a subsequently aborted child are also
	discarded'; §20.4; ADR-020 D.4, H.5, H.6): ConformanceTreeBuilder inside a transaction builds
	into the parent's region; the grandchild #g, whose own children #g1 and #g2 succeed — merged
	into #g when they are established —, then fails, and its member #b handles the nested failure.
	The failed subtree's nodes, its merged descendants' included, are absent from the committed
	tree and their counts from the shared counter, while its sibling #b1 and the other subtrees are
	present, and the transaction commits."
	region := OwnedRegion create.
	counter := self newFlag.
	tree := Transaction atomic: [
		region allocateDuring: [
			ConformanceTreeBuilder build: ConformanceTransactionalAllocationTest treePlan counting: counter failing: #g ] ].
	self assert: #(#root #a #a1 #a2 #b #b1 #c) asArray equals: (ConformanceTreeBuilder payloadsOf: tree).
	self assert: 7 equals: (counter at: 1).
	hashes := (ConformanceTreeBuilder hashesOf: tree) collect: [ :each | each printString ].
	failedHashes := ((self notesBeginningWith: 'node #g') collect: [ :each | (each substrings: ' ') last ]) asArray.
	self assert: failedHashes size >= 3.
	self deny: (failedHashes anySatisfy: [ :each | hashes includes: each ])
]

{ #category : #tests }
ConformanceTransactionalAllocationTest >> testAParentRetryDiscardsTheRecursiveGraph [
	<conforms: 'F-34.3-169'>
	| conflict out counter log script second committed first secondHashes |
	"§34.3 'parent retry discarding the tentative recursive graph' (§4.22.9: 'parent retry discards
	the corresponding tentative allocation graph'; §20.3; ADR-020 E.3, H.5), order
	retryDiscardsRecursiveGraph: a task builds a tree with ConformanceTreeBuilder inside a
	transaction that is held at #atomicBeforeCommit while the test writes a cell it read; the
	commit fails and the retried transaction builds the tree again. Every node of the committed
	tree is one the second attempt noted, none the first: the first attempt's graph went with it."
	conflict := self newFlag.
	out := self newFlag.
	counter := self newFlag.
	log := self newLog.
	script := ScheduleScript named: #retryDiscardsRecursiveGraph.
	script checkpoint: #atomicBeforeCommit for: 'parent169' occurrence: 1.
	script checkpoint: #conflictWritten169.
	script order: #conflictWritten169 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent169' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceTransactionalAllocationTest buildTreeIn: 'parent169' conflict: conflict out: out counter: counter log: log ].
		Checkpoint await: #atomicBeforeCommit.
		conflict at: 1 put: 1.
		Checkpoint reach: #conflictWritten169.
		self assert: #done equals: task observation value ].
	self assert: 2 equals: (self arrivalsAt: #attempt169).
	second := self indexOf: #attempt169 occurrence: 2.
	committed := (self entriesOf: log) collect: [ :each | each printString ].
	first := self nodeHashesNotedFrom: 1 to: second.
	secondHashes := self nodeHashesNotedFrom: second to: self trace size.
	self assert: 10 equals: committed size.
	self assert: (committed allSatisfy: [ :each | secondHashes includes: each ]).
	self deny: (committed anySatisfy: [ :each | first includes: each ]).
	self assert: 10 equals: (counter at: 1)
]
