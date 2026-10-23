"The recursive construction of spec §4.22.11 (TreeBuilder, Examples-ProgrammingModel) for the
transactional rows of stage 6 (F-34.3-168, F-34.3-169; ADR-020 H.5, H.6): build:counting:failing:
answers the node of a plan — an Array { payload. childPlans }, a read-only literal that crosses
every callback boundary —, a ConformanceGraphNode allocated in the caller's selected allocation
domain (under its default allocation lease in a callback, §4.21.2), after it has counted the node
in cell 1 of a shared counter and noted the node's identity hash ('node <payload> <hash>'). Its
children are built in parallel callbacks, each one a closed child of its invoker's family inside a
transaction (ADR-020 H.6), and installed into the node's children Array; no allocation plan is
written.

Two departures from TreeBuilder, both for observation: each child is built by a parallelCollect: of
its own, so that a builder handling one child's CollectionFailure keeps its other children's
results (a failed parallelCollect: delivers no partial result, §11.6) and leaves the failed child
out; and a plan whose payload is the given failing Symbol fails after its own children have been
built — the 'grandchild whose own children succeeded' of F-34.3-168. The counter's increments are
shared writes: a failed builder's, and those its established descendants merged into it, leave
with its discarded contribution (§20.4, §4.22.9)."
Class {
	#name : #ConformanceTreeBuilder,
	#superclass : #IdentityObject,
	#category : 'Conformance-Allocation'
}

{ #category : #notes }
ConformanceTreeBuilder class >> note: aString [
	"Arrive at the checkpoint named aString: a note that survives every rollback."
	Checkpoint reach: aString asSymbol
]

{ #category : #building }
ConformanceTreeBuilder class >> build: plan counting: aCounter failing: aSymbolOrNil [
	"The node of plan and its subtree; a plan whose payload is aSymbolOrNil fails after building
	its children, and its invoker, a builder, leaves it out."
	| node children |
	node := ConformanceGraphNode payload: (plan at: 1).
	aCounter at: 1 put: (aCounter at: 1) + 1.
	self note: 'node ' , (plan at: 1) printString , ' ' , node identityHash printString.
	children := OrderedCollection new.
	(plan at: 2) do: [ :childPlan |
		[ children add: ((Array with: childPlan)
				parallelCollect: [ :each | ConformanceTreeBuilder build: each counting: aCounter failing: aSymbolOrNil ]) first ]
			on: CollectionFailure
			do: [ :failure | failure return: nil ] ].
	node children: children asArray.
	(plan at: 1) == aSymbolOrNil ifTrue: [ Error signal: 'the builder of ' , aSymbolOrNil printString , ' fails' ].
	^ node
]

{ #category : #walking }
ConformanceTreeBuilder class >> payloadsOf: aNode [
	"The payloads of aNode's tree in preorder, as an Array."
	| result |
	result := OrderedCollection new.
	self walk: aNode into: result collecting: [ :node | node payload ].
	^ result asArray
]

{ #category : #walking }
ConformanceTreeBuilder class >> hashesOf: aNode [
	"The identity hashes of aNode's tree's nodes in preorder, as an Array."
	| result |
	result := OrderedCollection new.
	self walk: aNode into: result collecting: [ :node | node identityHash ].
	^ result asArray
]

{ #category : #walking }
ConformanceTreeBuilder class >> walk: aNode into: aCollection collecting: aBlock [
	"Add aBlock's value for aNode, then walk its children, empty slots skipped."
	aCollection add: (aBlock value: aNode).
	aNode children isNil ifFalse: [
		aNode children do: [ :child |
			child isNil ifFalse: [ self walk: child into: aCollection collecting: aBlock ] ] ]
]
