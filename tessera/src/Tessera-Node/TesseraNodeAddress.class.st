"I am where a home replica of a node process finds its log (the TESSERA session's TM3 design, slice 3c): the node's id, the shared reference of its loop's inbox (TesseraNodeLoop; a queue of many producers) and that of the loop's life cell (1 while it runs, 2 once it stopped). The home asks me for its port (TesseraNodeLogPort) in its own turn. newInbox and newLife make the two for a loop."
Class {
	#name : #TesseraNodeAddress,
	#superclass : #TesseraLogAddress,
	#kind : #value,
	#fields : [ #node, #inbox, #life ],
	#equalityKey : [ #node, #inbox, #life ],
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
	^ TesseraNodeLogPort node: node inbox: inbox life: life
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
