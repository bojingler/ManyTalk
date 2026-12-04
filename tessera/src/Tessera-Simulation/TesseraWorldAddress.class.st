"I am where a home replica of a simulated group finds its log: the world actor's reference, the voter whose replica it is, the home it is a replica of (several homes in one group since TM5's slice 5a2), and the incarnation of that voter's process (a replica of an earlier incarnation is ignored by the world). The home asks me for its port (TesseraWorldLogPort) in its own turn."
Class {
	#name : #TesseraWorldAddress,
	#superclass : #TesseraLogAddress,
	#kind : #value,
	#fields : [ #world, #node, #home, #incarnation ],
	#equalityKey : [ #world, #node, #home, #incarnation ],
	#category : 'Tessera-Simulation'
}

{ #category : #ports }
TesseraWorldAddress >> newPort [
	^ TesseraWorldLogPort world: world node: node home: home incarnation: incarnation
]

{ #category : #'instance creation' }
TesseraWorldAddress class >> world: aWorld node: aNode home: aHome incarnation: anIncarnation [
	^ self basicNew setWorld: aWorld node: aNode home: aHome incarnation: anIncarnation; complete
]

{ #category : #initialization }
TesseraWorldAddress >> setWorld: aWorld node: aNode home: aHome incarnation: anIncarnation [
	world := aWorld.
	node := aNode.
	home := aHome.
	incarnation := anIncarnation
]
