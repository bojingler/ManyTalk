"Example 39 of spec §33.6: the wrapped private result. A callback result that is rejected when it is
returned directly is delivered, unchecked and unusable, when it is returned inside an object of the
callback's default allocation lease (§4.21.5, §7.5, §11.4).

	Result validation examines the reference that a child returns. It does not examine what that
	reference reaches. Wrapping a rejected result does not make it deliverable. It makes the
	rejection late.

Both callbacks build their node in a region of their own, which ends with them:

	direct := items parallelCollect: [ :item | | region |
		region := OwnedRegion create.
		region allocateDuring: [ ExampleGraphNode payload: item ] ].

	wrapped := items parallelCollect: [ :item | | region node |
		region := OwnedRegion create.
		node := region allocateDuring: [ ExampleGraphNode payload: item ].
		{ node } ].

direct: a callback fails with BoundaryViolation, which cancels its siblings, and the operation signals
a CollectionFailure that names each callback that failed, by its position. wrapped: the operation succeeds. The arrays are the invoker's, allocated
under the callbacks' default leases; the nodes in them are nobody's. == and isNil answer, and every
access to a node's state is an OwnershipError that no retry cures. It is not an AccessSuspended,
which refines OwnershipError and says that authority is present and comes back: a handler meant for
this mistake excludes it.

This follows from two rules and is no gap to be closed: a child may keep references to its own
regions in its fresh storage, so such a store is not examined, and a result's passage examines one
reference, not the graph behind it. The repair is in the callback, in one of three forms:

- the result is to be the invoker's: create no region, allocate under the default lease;
- it is to be a separately owned unit: parallelCollectTransfer: with TransferResult build:, which
  examines every member of the unit, so that a mistake inside the graph is reported at the operation;
- it carries data only: answer a completed value.

The same lateness holds wherever a child's result passes: a fork's value, a reduction's operands and
its answer. See docs/understand/programming-model/39-wrapped-private-result.md."
Class {
	#name : #Example39WrappedPrivateResult,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example39WrappedPrivateResult >> testTheWrappedPrivateResult [
	<conforms: 'E-33.6-39'>
	| items failure wrapped node usable units values |
	items := #(10 20 30).
	"Returned directly: rejected at the operation. The first failure cancels the other callbacks, so
	how many fail depends on how far they were."
	failure := [ items parallelCollect: [ :item |
		| region |
		region := OwnedRegion create.
		region allocateDuring: [ ExampleGraphNode payload: item ] ] ]
			on: CollectionFailure
			do: [ :signalled | signalled return: signalled ].
	self deny: failure failures isEmpty.
	self assert: failure positions size equals: failure failures size.
	self assert: (failure positions allSatisfy: [ :each | each between: 1 and: 3 ]).
	self assert: (failure failures allSatisfy: [ :each | each className == #BoundaryViolation ]).
	"Returned inside an array of the default lease: delivered as a success."
	wrapped := items parallelCollect: [ :item |
		| region made |
		region := OwnedRegion create.
		made := region allocateDuring: [ ExampleGraphNode payload: item ].
		{ made } ].
	self assert: 3 equals: wrapped size.
	"The arrays are the invoker's, to read and to write. The nodes have an identity and no more."
	node := wrapped first first.
	self assert: node == wrapped first first.
	self deny: node == wrapped last first.
	self deny: node isNil.
	2 timesRepeat: [ self assert: #OwnershipError equals: (ExampleFault of: [ node payload ]) ].
	self assert: #OwnershipError equals: (ExampleFault of: [ node setPayload: 11 ]).
	wrapped first at: 1 put: nil.
	self assert: wrapped first first isNil.
	"What to write instead. For the invoker: no region, the default lease."
	usable := items parallelCollect: [ :item | { ExampleGraphNode payload: item } ].
	usable first first setPayload: 11.
	self assert: #(11 20 30) asArray equals: (usable collect: [ :each | each first payload ]) asArray.
	"A unit of its own: every member is examined, and the roots are claimed."
	units := items parallelCollectTransfer: [ :item | TransferResult build: [ ExampleGraphNode payload: item ] ].
	units first setPayload: 11.
	self assert: #(11 20 30) asArray equals: (units collect: [ :each | each payload ]) asArray.
	"Data only: a value."
	values := items parallelCollect: [ :item | item -> (item * 2) ].
	self assert: 20 equals: values first value
]

{ #category : #examples }
Example39WrappedPrivateResult >> testTheSameInTheResultOfAFork [
	"The lateness belongs to the passage of a child's result, not to collections: a fork's value is
	refused where the reference itself is private, and delivered where it is wrapped."
	| delivered |
	delivered := TaskScope run: [ :scope |
		| wrapped |
		wrapped := scope fork: [ { OwnedRegion create allocateDuring: [ ExampleGraphNode payload: 1 ] } ].
		scope join.
		wrapped value ].
	self assert: #OwnershipError equals: (ExampleFault of: [ delivered first payload ]).
	self
		should: [ TaskScope run: [ :scope |
			scope fork: [ OwnedRegion create allocateDuring: [ ExampleGraphNode payload: 1 ] ].
			scope join ] ]
		raise: ScopeFailure
]
