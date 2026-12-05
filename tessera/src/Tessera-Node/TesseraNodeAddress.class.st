"I am where a home replica of a node process finds its log (the TESSERA session's TM3 design, slice 3c): the node's id, the shared reference of its loop's inbox (TesseraNodeLoop; a queue of many producers) and that of the loop's life cell (1 while it runs, 2 once it stopped), and the ID of the replica's home where the node runs several homes of its group (TM5's slice 5i1; nil for a node of one home). The home asks me for its port (TesseraNodeLogPort) in its own turn. newInbox and newLife make the two for a loop; forHome: is the address of another replica of the same node."
Class {
	#name : #TesseraNodeAddress,
	#superclass : #TesseraLogAddress,
	#kind : #value,
	#fields : [ #node, #inbox, #life, #home ],
	#equalityKey : [ #node, #inbox, #life, #home ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraNodeAddress class >> newInbox [
	"The shared reference of a fresh inbox for a node loop: a queue that the home's port, a controller and the tests put on."
	^ (SharedQueue new: 64 producers: #many consumers: #one) reference
]

{ #category : #'instance creation' }
TesseraNodeAddress class >> newLife [
	"The shared reference of a fresh life cell for a node loop: 0 before it runs, 1 while it runs, 2 once it stopped."
	^ SharedStorage size: 1 initial: 0
]

{ #category : #'instance creation' }
TesseraNodeAddress class >> node: anId inbox: anInboxReference life: aLifeReference [
	^ self basicNew setNode: anId inbox: anInboxReference life: aLifeReference; complete
]

{ #category : #accessing }
TesseraNodeAddress >> inbox [
	^ inbox
]

{ #category : #accessing }
TesseraNodeAddress >> life [
	^ life
]

{ #category : #ports }
TesseraNodeAddress >> newPort [
	^ TesseraNodeLogPort node: node home: home inbox: inbox life: life
]

{ #category : #accessing }
TesseraNodeAddress >> node [
	^ node
]

{ #category : #initialization }
TesseraNodeAddress >> setNode: anId inbox: anInboxReference life: aLifeReference [
	node := anId.
	inbox := anInboxReference.
	life := aLifeReference
]

{ #category : #'instance creation' }
TesseraNodeAddress class >> node: anId home: aHome inbox: anInboxReference life: aLifeReference [
	"The address of the replica of aHome on node anId (TM5's slice 5i1)."
	^ self basicNew setNode: anId inbox: anInboxReference life: aLifeReference; setHome: aHome; complete
]

{ #category : #accessing }
TesseraNodeAddress >> forHome: aHome [
	"The address of the replica of aHome on my node, through my loop's inbox and life cell."
	^ self class node: node home: aHome inbox: inbox life: life
]

{ #category : #accessing }
TesseraNodeAddress >> home [
	"The ID of my replica's home, or nil on a node of one home."
	^ home
]

{ #category : #initialization }
TesseraNodeAddress >> setHome: aHome [
	home := aHome
]
