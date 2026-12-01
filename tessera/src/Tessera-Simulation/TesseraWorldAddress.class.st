"I am where a home replica of a simulated group finds its log: the world actor's reference, the voter whose home it is, and the incarnation of that voter's process (a home of an earlier incarnation is ignored by the world). The home asks me for its port (TesseraWorldLogPort) in its own turn."
Class {
	#name : #TesseraWorldAddress,
	#superclass : #TesseraLogAddress,
	#kind : #value,
	#fields : [ #world, #node, #incarnation ],
	#equalityKey : [ #world, #node, #incarnation ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraWorldAddress class >> world: aWorld node: aNode incarnation: anIncarnation [
	^ self basicNew setWorld: aWorld node: aNode incarnation: anIncarnation; complete
]

{ #category : #ports }
TesseraWorldAddress >> newPort [
	^ TesseraWorldLogPort world: world node: node incarnation: incarnation
]

{ #category : #initialization }
TesseraWorldAddress >> setWorld: aWorld node: aNode incarnation: anIncarnation [
	world := aWorld.
	node := aNode.
	incarnation := anIncarnation
]
