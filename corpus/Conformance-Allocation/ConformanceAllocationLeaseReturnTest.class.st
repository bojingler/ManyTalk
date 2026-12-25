"The explicit return of an allocation lease (spec §4.21.9, §4.16.1; ADR-018 B.6, C.2 as amended for
0.10.0; the §34.3 'Delegated allocation' bullets): an execution cannot return a lease that it is
running on. A refused return is OwnershipError before effect — the lease stays live, its fresh
storage excluded, every allocation-domain binding as it was —, and a permitted one ends the lease
while the child goes on.

- F-34.3-503: a default lease is never returned explicitly: the child allocates under it as
  before, the invoker reaches the storage only after settlement.
- F-34.3-504: an explicit lease inside its own allocateDuring: body, also while an inner binding
  selects another domain and in a handler that runs while the body is active; once every body has
  ended the return is permitted.
- F-34.3-505: while the holder evaluates a block of a settled descendant whose default allocations
  consolidated into the lease, and while it signals or handles an exception of such a descendant
  (its default action included).
- F-34.3-506: from a block the holder created in a body of the lease and evaluates after the body
  exited: permitted, since the holder's blocks never lie in its own explicit lease (§4.21.4).
- F-34.3-510: such a block runs on after the return, allocates under the default lease, and meets
  OwnershipError at a surviving allocation of the lease.
- F-34.3-515: after a return the destination owner reaches the survivors before the child settles,
  the child does not, allocateDuring: is refused before its body, and the child's other
  allocations go on.

The refusal inside a transaction, which holds for every lease, is ConformanceLeaseReturnTest's
(Conformance-TransactionLocal). The holders run class-side methods, so a child captures only the
logs and the storage its plan lends it."
Class {
	#name : #ConformanceAllocationLeaseReturnTest,
	#superclass : #ConformanceAllocationCase,
	#category : 'Conformance-Allocation'
}

{ #category : #running }
ConformanceAllocationLeaseReturnTest class >> run: aBlock under: aPlan [
	"Fork aBlock, which takes the child's ChildAuthority, under aPlan in a scope of its own and
	answer its result after the join."
	^ TaskScope run: [ :scope |
		| child |
		child := scope fork: aBlock under: aPlan.
		scope join.
		child value ]
]

{ #category : #holders }
ConformanceAllocationLeaseReturnTest class >> returnDefaultLeaseInstallingInto: slots authority: anAuthority log: aLog [
	"F-34.3-503's child: with a node allocated, try to return the default lease, allocate another
	node that holds the first, install it into the borrowed slot 1 of slots, return the slot's
	borrow and wait until the owner has looked."
	| lease earlier later |
	lease := AllocationDomain defaultLease.
	earlier := ConformanceGraphNode payload: #earlier.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ lease return ]) in: aLog.
	ConformanceAllocationCase logEntry: lease isReturned in: aLog.
	ConformanceAllocationCase logEntry: earlier payload in: aLog.
	later := ConformanceGraphNode payload: #later children: 1.
	later link: earlier.
	slots at: 1 put: later.
	anAuthority leases first return.
	Checkpoint reach: #installed503.
	Checkpoint await: #ownerLooked503.
	^ later
]

{ #category : #holders }
ConformanceAllocationLeaseReturnTest class >> returnInsideBodiesOf: growth log: aLog [
	"F-34.3-504's holder: try to return growth in a body of it, in a body of it inside which a region
	of the holder's own is selected, in one inside which its default lease is, and in a handler of an
	exception signalled in a body — each refusal followed by an allocation the body makes —, then
	after the bodies. Answers the nodes allocated under growth, an Array."
	| own nodes |
	own := OwnedRegion create.
	nodes := Array new: 4.
	nodes at: 1 put: (growth allocateDuring: [
		| first |
		first := ConformanceGraphNode payload: 1 children: 1.
		ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ growth return ]) in: aLog.
		(ConformanceGraphNode payload: 11 children: 1) link: first; yourself ]).
	nodes at: 2 put: (growth allocateDuring: [
		own allocateDuring: [
			ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ growth return ]) in: aLog ].
		ConformanceGraphNode payload: 2 children: 1 ]).
	nodes at: 3 put: (growth allocateDuring: [
		AllocationDomain defaultLease allocateDuring: [
			ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ growth return ]) in: aLog ].
		ConformanceGraphNode payload: 3 children: 1 ]).
	nodes at: 4 put: ([ growth allocateDuring: [
			Warning signal: 'inside the body'.
			ConformanceGraphNode payload: 4 children: 1 ] ]
		on: Warning
		do: [ :e |
			ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ growth return ]) in: aLog.
			e resume: nil ]).
	ConformanceAllocationCase logEntry: growth isReturned in: aLog.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ growth return ]) in: aLog.
	ConformanceAllocationCase logEntry: growth isReturned in: aLog.
	^ nodes
]

{ #category : #holders }
ConformanceAllocationLeaseReturnTest class >> descendantUnder: growth making: aBlock [
	"What a settled descendant left in growth's storage: a child forked while growth is selected
	evaluates aBlock, which answers an Array of objects of its default storage; the child settles and
	its storage consolidates into growth (§4.22.6). Answers that Array."
	^ growth allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope fork: aBlock.
			scope join.
			child value ] ]
]

{ #category : #holders }
ConformanceAllocationLeaseReturnTest class >> returnWhileUsingADescendantsObjects: growth log: aLog [
	"F-34.3-505's holder: try to return growth from inside a settled descendant's block, in a handler
	of a descendant's exception, in a handler that its default action's Warning reaches while the
	signal is active, and in a handler that lets it pass on to an outer one; then, with nothing of
	growth in use, return it and signal the exception again."
	| left block failure asking |
	left := self descendantUnder: growth making: [
		{ [ :action | action value ]. ZeroDivide new. ConformanceAskingNotification new } ].
	block := left at: 1.
	failure := left at: 2.
	asking := left at: 3.
	ConformanceAllocationCase
		logEntry: (block value: [ ConformanceAllocationCase faultOf: [ growth return ] ])
		in: aLog.
	ConformanceAllocationCase
		logEntry: ([ failure signal. #notHandled ]
			on: ZeroDivide
			do: [ :e | e return: (ConformanceAllocationCase faultOf: [ growth return ]) ])
		in: aLog.
	ConformanceAllocationCase
		logEntry: ([ asking signal ]
			on: Warning
			do: [ :e | e resume: (ConformanceAllocationCase faultOf: [ growth return ]) ])
		in: aLog.
	ConformanceAllocationCase
		logEntry: ([ [ failure signal. #notHandled ] on: ZeroDivide do: [ :e | e pass ] ]
			on: ZeroDivide
			do: [ :e | e return: (ConformanceAllocationCase faultOf: [ growth return ]) ])
		in: aLog.
	ConformanceAllocationCase logEntry: growth isReturned in: aLog.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ growth return ]) in: aLog.
	ConformanceAllocationCase logEntry: growth isReturned in: aLog.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ failure signal ]) in: aLog.
	^ #done
]

{ #category : #holders }
ConformanceAllocationLeaseReturnTest class >> returnFromABlockOf: growth log: aLog [
	"F-34.3-506's holder: create a block in a body of growth and evaluate it once the body has exited:
	it returns growth."
	| block |
	block := growth allocateDuring: [ [ growth return. #returned ] ].
	ConformanceAllocationCase logEntry: growth isReturned in: aLog.
	ConformanceAllocationCase logEntry: block value in: aLog.
	ConformanceAllocationCase logEntry: growth isReturned in: aLog.
	^ #done
]

{ #category : #holders }
ConformanceAllocationLeaseReturnTest class >> evaluateABlockAfterTheReturnOf: growth log: aLog [
	"F-34.3-510's holder: create a block in a body of growth beside a node allocated there, return
	growth and evaluate the block: it runs, reads the node and allocates another. Answers the node the
	block allocated."
	| block var kept |
	block := growth allocateDuring: [
		kept := ConformanceGraphNode payload: #kept.
		[ ConformanceAllocationCase logEntry: #bodyRuns in: aLog.
		  ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ kept payload ]) in: aLog.
		  ConformanceGraphNode payload: #fresh children: 1 ] ].
	growth return.
	^ block value
]

{ #category : #holders }
ConformanceAllocationLeaseReturnTest class >> continueAfterTheReturnOf: growth installingInto: slots authority: anAuthority log: aLog [
	"F-34.3-515's holder: install a node allocated under growth into the borrowed slot 1 of slots,
	return growth and the borrow, and wait until the owner has written the node; then try the node and
	growth, and answer a node allocated under the default lease."
	| node |
	node := growth allocateDuring: [ ConformanceGraphNode payload: #built ].
	slots at: 1 put: node.
	growth return.
	anAuthority leases first return.
	Checkpoint reach: #returned515.
	Checkpoint await: #ownerWrote515.
	ConformanceAllocationCase logEntry: (ConformanceAllocationCase faultOf: [ node payload ]) in: aLog.
	ConformanceAllocationCase
		logEntry: (ConformanceAllocationCase faultOf: [
			growth allocateDuring: [ ConformanceAllocationCase logEntry: #bodyBegan in: aLog ] ])
		in: aLog.
	^ ConformanceGraphNode payload: #other children: 1
]

{ #category : #fixtures }
ConformanceAllocationLeaseReturnTest >> assertChildrenOf: aNode liveIn: aRegion [
	"Fail unless aNode's children Array is a member of aRegion: only a member's range registers."
	self shouldnt: [ aRegion registerRangeOf: aNode children from: 1 length: 1 ] raise: InvalidFootprint
]

{ #category : #tests }
ConformanceAllocationLeaseReturnTest >> testADefaultLeaseIsNeverReturnedExplicitly [
	<conforms: 'F-34.3-503'>
	| region parent slots footprint log result |
	"§34.3 'an explicit return of a child's default allocation lease signaling OwnershipError before
	effect: the child's later allocations still made under that lease and delivered to the invoking
	execution after settlement, and the invoking execution excluded from the child's fresh storage
	until then'; §4.21.9. The child's return of its default lease is refused and changes nothing: the
	lease is not returned, the node allocated before stays the child's, and what it allocates
	afterwards installs into the owner's slot, since it is the owner's region's. The owner reads the
	installed reference while the child waits and is excluded from its contents (AccessSuspended);
	after the settlement it reads both nodes."
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	result := region allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope
				fork: [ :authority |
					ConformanceAllocationLeaseReturnTest
						returnDefaultLeaseInstallingInto: slots
						authority: authority
						log: log ]
				under: (BorrowRequest exclusive: footprint).
			Checkpoint await: #installed503.
			self assert: #AccessSuspended equals: (self class faultOf: [ (slots at: 1) payload ]).
			Checkpoint reach: #ownerLooked503.
			scope join.
			child value ] ].
	self assert: #(#OwnershipError false #earlier) asArray equals: (self entriesOf: log).
	self assert: result == (slots at: 1).
	self assert: #later equals: result payload.
	self assert: #earlier equals: result link payload.
	self assertChildrenOf: result liveIn: region
]

{ #category : #tests }
ConformanceAllocationLeaseReturnTest >> testALeaseIsNotReturnedInsideItsOwnBody [
	<conforms: 'F-34.3-504'>
	| region log nodes |
	"§34.3 'an explicit return of an explicit allocation lease inside its own allocateDuring: body
	signaling OwnershipError: the lease staying live and later allocations in the body going to its
	destination'; §4.21.9 ('The lease stays in use while an inner binding selects another allocation
	domain'; 'A handler that runs while the body in which the exception was signaled is still active
	finds the lease in use by the first case'). Refused in a body, in a body inside which another
	region or the default lease is selected, and in a handler of a Warning signalled in a body, which
	it resumes; what each body allocates afterwards is a member of the destination. After the bodies
	the return is permitted."
	region := OwnedRegion create.
	log := self newLog.
	nodes := self class
		run: [ :authority |
			ConformanceAllocationLeaseReturnTest
				returnInsideBodiesOf: (authority allocationNamed: #growth)
				log: log ]
		under: (AllocationRequest into: region named: #growth).
	self
		assert: #(#OwnershipError #OwnershipError #OwnershipError #OwnershipError false #ok true) asArray
		equals: (self entriesOf: log).
	self assert: #(11 2 3 4) asArray equals: (nodes collect: [ :each | each payload ]) asArray.
	nodes do: [ :each | self assertChildrenOf: each liveIn: region ].
	self assertChildrenOf: nodes first link liveIn: region
]

{ #category : #tests }
ConformanceAllocationLeaseReturnTest >> testALeaseIsNotReturnedWhileADescendantsObjectRuns [
	<conforms: 'F-34.3-505'>
	"§34.3 'an explicit return of an explicit allocation lease by a child that is evaluating a block of
	a settled descendant whose default allocations have consolidated into the lease, and by a child
	that is handling a signal of an exception of such a descendant, signaling OwnershipError before
	effect'; §4.21.9, §4.22.6, §6.8.11, §5.5.6. A child of the holder, forked while the lease is
	selected, leaves a block and two exceptions there. The return is refused inside the block, in a
	handler of the exception, in a handler reached from the exception's default action and in an outer
	handler it is passed to; the lease stays live throughout. With none of them in use it is returned,
	and the exception can no longer be signalled: signal is an access to it. For a holder with a
	default lease and for one with private allocation."
	#(false true) do: [ :private |
		| log request |
		log := self newLog.
		request := AllocationRequest into: OwnedRegion create named: #growth.
		self class
			run: [ :authority |
				ConformanceAllocationLeaseReturnTest
					returnWhileUsingADescendantsObjects: (authority allocationNamed: #growth)
					log: log ]
			under: (private ifTrue: [ request , AllocationRequest private ] ifFalse: [ request ]).
		self
			assert: #(#OwnershipError #OwnershipError #OwnershipError #OwnershipError false #ok true #OwnershipError) asArray
			equals: (self entriesOf: log) ]
]

{ #category : #tests }
ConformanceAllocationLeaseReturnTest >> testTheHoldersOwnBlockReturnsTheLease [
	<conforms: 'F-34.3-506'>
	"§34.3 'an explicit return of an explicit allocation lease from inside a block that its child
	created in an allocateDuring: body of the lease, evaluated after that body has exited, being
	permitted'; §4.21.9, §4.21.4 (the blocks an execution creates never lie in the footprint of its own
	explicit lease). For a holder with a default lease and for one with private allocation."
	#(false true) do: [ :private |
		| log request |
		log := self newLog.
		request := AllocationRequest into: OwnedRegion create named: #growth.
		self class
			run: [ :authority |
				ConformanceAllocationLeaseReturnTest
					returnFromABlockOf: (authority allocationNamed: #growth)
					log: log ]
			under: (private ifTrue: [ request , AllocationRequest private ] ifFalse: [ request ]).
		self assert: #(false #returned true) asArray equals: (self entriesOf: log) ]
]

{ #category : #tests }
ConformanceAllocationLeaseReturnTest >> testABlockOfTheBodyRunsAfterTheReturn [
	<conforms: 'F-34.3-510'>
	| home region log fresh |
	"§34.3 'a block created in such a body being evaluated by its creator after the explicit return of
	the lease: its body running, an allocation that it makes following the child's default allocation
	lease, and its access to a surviving allocation of the lease failing with OwnershipError';
	§4.21.9 ('the child's blocks, contexts, and exceptions are not among those allocations'). The
	holder is forked while the owner has selected home, so its default lease leads there and the
	explicit one into region: the node the block allocates is a member of home."
	home := OwnedRegion create.
	region := OwnedRegion create.
	log := self newLog.
	fresh := home allocateDuring: [
		self class
			run: [ :authority |
				ConformanceAllocationLeaseReturnTest
					evaluateABlockAfterTheReturnOf: (authority allocationNamed: #growth)
					log: log ]
			under: (AllocationRequest into: region named: #growth) ].
	self assert: #(#bodyRuns #OwnershipError) asArray equals: (self entriesOf: log).
	self assert: #fresh equals: fresh payload.
	self assertChildrenOf: fresh liveIn: home
]

{ #category : #tests }
ConformanceAllocationLeaseReturnTest >> testTheOwnerReachesTheSurvivorsAfterTheReturn [
	<conforms: 'F-34.3-515'>
	| home region parent slots footprint log other |
	"§34.3 'an explicit return of an explicit allocation lease after its allocateDuring: body has
	exited: the destination owner accessing the surviving allocations before the child settles, the
	child's access to them and a later allocateDuring: on the lease failing with OwnershipError, and
	the child's other allocations continuing under its default allocation lease'; §4.21.9. The holder
	installs a node allocated under the lease into the owner's slot and returns the lease and the
	borrow; the owner, the holder still running, reads and writes the node; then the holder's read of
	it and a body on the lease are refused, the body not begun, and the node it answers is a member of
	home, the region its default lease leads to."
	home := OwnedRegion create.
	region := OwnedRegion create.
	parent := self ownerGraphIn: region slots: 1.
	slots := parent children.
	footprint := region registerRangeOf: slots from: 1 length: 1.
	log := self newLog.
	other := home allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope
				fork: [ :authority |
					ConformanceAllocationLeaseReturnTest
						continueAfterTheReturnOf: (authority allocationNamed: #growth)
						installingInto: slots
						authority: authority
						log: log ]
				under: (BorrowRequest exclusive: footprint) , (AllocationRequest into: region named: #growth).
			Checkpoint await: #returned515.
			self assert: #built equals: (slots at: 1) payload.
			(slots at: 1) payload: #ownerWrote.
			Checkpoint reach: #ownerWrote515.
			scope join.
			child value ] ].
	self assert: #(#OwnershipError #OwnershipError) asArray equals: (self entriesOf: log).
	self assert: #ownerWrote equals: (slots at: 1) payload.
	self assert: #other equals: other payload.
	self assertChildrenOf: other liveIn: home
]
