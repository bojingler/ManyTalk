"A table in a balanced search tree. A key answers compareTo:. A node is red or black: no red one has a red child,
and every way from the root down passes as many black ones.
Ported from CD/RedBlackTree.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdRedBlackTree,
	#superclass : #IdentityObject,
	#instVars : [ #root ],
	#category : 'AWFY-CD'
}

{ #category : #searching }
CdRedBlackTree class >> treeMinimum: aNode [
	| var current |
	current := aNode.
	[ current left notNil ] whileTrue: [ current := current left ].
	^ current
]

{ #category : #accessing }
CdRedBlackTree >> at: key [
	| node |
	node := self findNode: key.
	^ node isNil ifTrue: [ nil ] ifFalse: [ node value ]
]

{ #category : #accessing }
CdRedBlackTree >> at: key put: value [
	"Answer the value that stood at key before, or nil."
	| insertionResult var x |
	insertionResult := self treeAt: key insert: value.
	insertionResult isNewEntry ifFalse: [ ^ insertionResult oldValue ].
	x := insertionResult newNode.
	[ x ~= root and: [ x parent color = #red ] ] whileTrue: [
		x parent == x parent parent left
			ifTrue: [
				| y |
				y := x parent parent right.
				(y notNil and: [ y color = #red ])
					ifTrue: [
						"Case 1"
						x parent color: #black.
						y color: #black.
						x parent parent color: #red.
						x := x parent parent ]
					ifFalse: [
						x == x parent right ifTrue: [
							"Case 2"
							x := x parent.
							self leftRotate: x ].
						"Case 3"
						x parent color: #black.
						x parent parent color: #red.
						self rightRotate: x parent parent ] ]
			ifFalse: [
				"The same with right and left exchanged"
				| y |
				y := x parent parent left.
				(y notNil and: [ y color = #red ])
					ifTrue: [
						"Case 1"
						x parent color: #black.
						y color: #black.
						x parent parent color: #red.
						x := x parent parent ]
					ifFalse: [
						x == x parent left ifTrue: [
							"Case 2"
							x := x parent.
							self rightRotate: x ].
						"Case 3"
						x parent color: #black.
						x parent parent color: #red.
						self leftRotate: x parent parent ] ] ].
	root color: #black.
	^ nil
]

{ #category : #removing }
CdRedBlackTree >> remove: key [
	"Answer the value that stood at key, or nil."
	| x y z xParent |
	z := self findNode: key.
	z isNil ifTrue: [ ^ nil ].
	"y is the node to take out of the tree, x its child that may take its place, or nil."
	y := (z left isNil or: [ z right isNil ]) ifTrue: [ z ] ifFalse: [ z successor ].
	x := y left notNil ifTrue: [ y left ] ifFalse: [ y right ].
	xParent := y parent.
	x notNil ifTrue: [ x parent: xParent ].
	y parent isNil
		ifTrue: [ root := x ]
		ifFalse: [
			y == y parent left
				ifTrue: [ y parent left: x ]
				ifFalse: [ y parent right: x ] ].
	y ~= z
		ifTrue: [
			y color = #black ifTrue: [ self remove: x andFixup: xParent ].
			y parent: z parent.
			y color: z color.
			y left: z left.
			y right: z right.
			z left notNil ifTrue: [ z left parent: y ].
			z right notNil ifTrue: [ z right parent: y ].
			z parent notNil
				ifTrue: [
					z parent left == z
						ifTrue: [ z parent left: y ]
						ifFalse: [ z parent right: y ] ]
				ifFalse: [ root := y ] ]
		ifFalse: [ y color = #black ifTrue: [ self remove: x andFixup: xParent ] ].
	^ z value
]

{ #category : #enumerating }
CdRedBlackTree >> forEach: aBlock [
	"Evaluate aBlock with each entry, in the order of the keys."
	| var current |
	root isNil ifTrue: [ ^ self ].
	current := CdRedBlackTree treeMinimum: root.
	[ current notNil ] whileTrue: [
		aBlock value: (CdRbtEntry new initialize: current key value: current value).
		current := current successor ]
]

{ #category : #private }
CdRedBlackTree >> findNode: key [
	| var current |
	current := root.
	[ current notNil ] whileTrue: [
		| comparisonResult |
		comparisonResult := key compareTo: current key.
		comparisonResult = 0 ifTrue: [ ^ current ].
		current := comparisonResult < 0 ifTrue: [ current left ] ifFalse: [ current right ] ].
	^ nil
]

{ #category : #private }
CdRedBlackTree >> treeAt: key insert: value [
	"Put value at key without a look at the colours."
	| var x var y z |
	y := nil.
	x := root.
	[ x notNil ] whileTrue: [
		| comparisonResult |
		y := x.
		comparisonResult := key compareTo: x key.
		comparisonResult < 0
			ifTrue: [ x := x left ]
			ifFalse: [
				comparisonResult > 0
					ifTrue: [ x := x right ]
					ifFalse: [
						| oldValue |
						oldValue := x value.
						x value: value.
						^ CdInsertResult new initialize: false node: nil value: oldValue ] ] ].
	z := CdNode new initialize: key value: value.
	z parent: y.
	y isNil
		ifTrue: [ root := z ]
		ifFalse: [
			(key compareTo: y key) < 0
				ifTrue: [ y left: z ]
				ifFalse: [ y right: z ] ].
	^ CdInsertResult new initialize: true node: z value: nil
]

{ #category : #private }
CdRedBlackTree >> leftRotate: x [
	| y |
	y := x right.
	"y's left subtree becomes x's right one."
	x right: y left.
	y left notNil ifTrue: [ y left parent: x ].
	"x's parent becomes y's."
	y parent: x parent.
	x parent isNil
		ifTrue: [ root := y ]
		ifFalse: [
			x == x parent left
				ifTrue: [ x parent left: y ]
				ifFalse: [ x parent right: y ] ].
	"x comes under y, on the left."
	y left: x.
	x parent: y.
	^ y
]

{ #category : #private }
CdRedBlackTree >> rightRotate: y [
	| x |
	x := y left.
	"x's right subtree becomes y's left one."
	y left: x right.
	x right notNil ifTrue: [ x right parent: y ].
	"y's parent becomes x's."
	x parent: y parent.
	y parent isNil
		ifTrue: [ root := x ]
		ifFalse: [
			y == y parent left
				ifTrue: [ y parent left: x ]
				ifFalse: [ y parent right: x ] ].
	"y comes under x, on the right."
	x right: y.
	y parent: x.
	^ x
]

{ #category : #private }
CdRedBlackTree >> remove: aNode andFixup: aParent [
	"A black node was taken out above aNode, which may be nil: colour and turn until every way down passes as many
	black ones again."
	| var x var xParent |
	x := aNode.
	xParent := aParent.
	[ x ~= root and: [ x isNil or: [ x color = #black ] ] ] whileTrue: [
		x == xParent left
			ifTrue: [
				"w is never nil: that follows from the rules of the colours."
				| var w |
				w := xParent right.
				w color = #red ifTrue: [
					"Case 1"
					w color: #black.
					xParent color: #red.
					self leftRotate: xParent.
					w := xParent right ].
				((w left isNil or: [ w left color = #black ]) and: [
					w right isNil or: [ w right color = #black ] ])
					ifTrue: [
						"Case 2"
						w color: #red.
						x := xParent.
						xParent := x parent ]
					ifFalse: [
						(w right isNil or: [ w right color = #black ]) ifTrue: [
							"Case 3"
							w left color: #black.
							w color: #red.
							self rightRotate: w.
							w := xParent right ].
						"Case 4"
						w color: xParent color.
						xParent color: #black.
						w right notNil ifTrue: [ w right color: #black ].
						self leftRotate: xParent.
						x := root.
						xParent := x parent ] ]
			ifFalse: [
				"The same with right and left exchanged"
				| var w |
				w := xParent left.
				w color = #red ifTrue: [
					"Case 1"
					w color: #black.
					xParent color: #red.
					self rightRotate: xParent.
					w := xParent left ].
				((w right isNil or: [ w right color = #black ]) and: [
					w left isNil or: [ w left color = #black ] ])
					ifTrue: [
						"Case 2"
						w color: #red.
						x := xParent.
						xParent := x parent ]
					ifFalse: [
						(w left isNil or: [ w left color = #black ]) ifTrue: [
							"Case 3"
							w right color: #black.
							w color: #red.
							self leftRotate: w.
							w := xParent left ].
						"Case 4"
						w color: xParent color.
						xParent color: #black.
						w left notNil ifTrue: [ w left color: #black ].
						self rightRotate: xParent.
						x := root.
						xParent := x parent ] ] ].
	x notNil ifTrue: [ x color: #black ]
]
