"The address of a node's loop whose port has the process of the home's turn end for want of memory, once: after the completion numbered at is committed and before the home applies it."
Class {
	#name : #TesseraEndedTurnAddress,
	#superclass : #TesseraLogAddress,
	#kind : #value,
	#fields : [ #node, #inbox, #life, #home, #at ],
	#equalityKey : [ #node, #home, #at ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraEndedTurnAddress class >> of: aNodeAddress at: aNumber [
	^ self basicNew setOf: aNodeAddress at: aNumber; complete
]

{ #category : #initialization }
TesseraEndedTurnAddress >> setOf: aNodeAddress at: aNumber [
	node := aNodeAddress node.
	inbox := aNodeAddress inbox.
	life := aNodeAddress life.
	home := aNodeAddress home.
	at := aNumber
]

{ #category : #ports }
TesseraEndedTurnAddress >> newPort [
	^ (TesseraEndedTurnPort node: node home: home inbox: inbox life: life) at: at; yourself
]
