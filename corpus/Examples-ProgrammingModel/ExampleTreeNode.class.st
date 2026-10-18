"The Node of TreeBuilder (spec §4.22.11, §4.22.12.5; examples 12, 13, 27 and 28 of §33.6): an
identity object with a payload, the Array of its child nodes, the size of its subtree and the
Process that created it. new records Processor activeProcess, so a tree records which logical
process built every node — a parallel branch's callbacks are distinct processes, a local branch
runs in its builder's process (§4.22.12.6) —, and children: counts the subtree by reading the
child nodes, which a builder may do only once their leases have consolidated into its own
(§4.22.7: a parent builder inspects completed subgraphs under its consolidated grant). A
Process is a protocol object, so a node allocated under a lease may hold it (ADR-018 B.4 step 5).
The class allocates nothing beyond what new and children: are given, in whatever allocation
domain the caller selected (§4.21.4)."
Class {
	#name : #ExampleTreeNode,
	#superclass : #IdentityObject,
	#instVars : [ 'payload', 'children', 'subtreeSize', 'builder' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #initialization }
ExampleTreeNode >> initialize [
	"Record the logical process that creates the node; a node without children is a subtree of
	one."
	builder := Processor activeProcess.
	subtreeSize := 1
]

{ #category : #accessing }
ExampleTreeNode >> payload [
	^ payload
]

{ #category : #accessing }
ExampleTreeNode >> payload: anObject [
	payload := anObject
]

{ #category : #accessing }
ExampleTreeNode >> children [
	"The child nodes, an Array in input order, or nil before children: is sent."
	^ children
]

{ #category : #accessing }
ExampleTreeNode >> children: anArray [
	"Install the child nodes and count the subtree, reading every child node: the builder
	inspects the subgraphs its children completed."
	children := anArray.
	subtreeSize := anArray inject: 1 into: [ :sum :child | sum + child subtreeSize ]
]

{ #category : #accessing }
ExampleTreeNode >> subtreeSize [
	"The number of nodes of the subtree, the receiver included."
	^ subtreeSize
]

{ #category : #accessing }
ExampleTreeNode >> builder [
	"The Process that created the receiver."
	^ builder
]

{ #category : #enumerating }
ExampleTreeNode >> nodesDo: aBlock [
	"Evaluate aBlock with the receiver and every node below it, in preorder."
	aBlock value: self.
	children isNil ifFalse: [ children do: [ :child | child nodesDo: aBlock ] ]
]

{ #category : #accessing }
ExampleTreeNode >> shape [
	"The tree as nested pairs { payload. childShapes }, comparable with = and with a plan's shape
	(ExampleTreePlan >> shape)."
	^ Array
		with: payload
		with: ((children ifNil: [ #() ]) collect: [ :child | child shape ]) asArray
]

{ #category : #accessing }
ExampleTreeNode >> builders [
	"The distinct Processes that built the receiver's subtree."
	| all |
	all := IdentitySet new.
	self nodesDo: [ :node | all add: node builder ].
	^ all
]

{ #category : #printing }
ExampleTreeNode >> printOn: aStream [
	aStream nextPutAll: 'an ExampleTreeNode('; print: payload; nextPut: $)
]
