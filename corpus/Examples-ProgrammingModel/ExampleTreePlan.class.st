"The plan of TreeBuilder (spec §4.22.11, which assumes that 'plan and its payloads satisfy
callback input boundaries'): a value with a payload and the plans of the children, the latter a
read-only Array (Array >> asReadOnlyCopy, ADR-018 F.7), so a plan is deeply shareable when its
payloads are and crosses into every callback as an input. payload:children: and leaf: build one;
height:fanOut: answers a complete tree of that height and fan-out with payloads numbered in
preorder, which examples 12, 27 and 28 build. height counts the edges of the longest path from
the root, the depth a known-depth policy grants (§4.22.12.2); nodeCount counts the nodes."
Class {
	#name : #ExampleTreePlan,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #payload, #children ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleTreePlan class >> payload: aValue children: plans [
	"The plan of a node holding aValue whose children are built from plans (a sequence of
	ExampleTreePlans), in order."
	^ self basicNew
		setPayload: aValue children: plans asArray asReadOnlyCopy;
		complete
]

{ #category : #'instance creation' }
ExampleTreePlan class >> leaf: aValue [
	^ self payload: aValue children: #()
]

{ #category : #'instance creation' }
ExampleTreePlan class >> height: height fanOut: fanOut [
	"A complete tree: every node above height has fanOut children; the payloads are 1, 2, 3, ...
	in preorder."
	^ (self height: height fanOut: fanOut from: 1) first
]

{ #category : #private }
ExampleTreePlan class >> height: height fanOut: fanOut from: first [
	"{ plan. next free payload } for a complete subtree of height whose root holds first."
	| children var next |
	next := first + 1.
	children := height = 0
		ifTrue: [ #() ]
		ifFalse: [
			(1 to: fanOut) collect: [ :i |
				| built |
				built := self height: height - 1 fanOut: fanOut from: next.
				next := built last.
				built first ] ].
	^ Array with: (self payload: first children: children) with: next
]

{ #category : #initialization }
ExampleTreePlan >> setPayload: aValue children: plans [
	payload := aValue.
	children := plans
]

{ #category : #accessing }
ExampleTreePlan >> payload [
	^ payload
]

{ #category : #accessing }
ExampleTreePlan >> children [
	"The children's plans, a read-only Array."
	^ children
]

{ #category : #accessing }
ExampleTreePlan >> height [
	"The edges of the longest path from the root to a leaf: 0 for a leaf."
	^ children inject: 0 into: [ :max :child | max max: child height + 1 ]
]

{ #category : #accessing }
ExampleTreePlan >> nodeCount [
	"The number of nodes."
	^ children inject: 1 into: [ :sum :child | sum + child nodeCount ]
]

{ #category : #accessing }
ExampleTreePlan >> shape [
	"The plan as nested pairs { payload. childShapes }, comparable with a built tree's shape."
	^ Array with: payload with: (children collect: [ :child | child shape ]) asArray
]

{ #category : #printing }
ExampleTreePlan >> printOn: aStream [
	aStream nextPutAll: 'an ExampleTreePlan('; print: payload; nextPut: $)
]
