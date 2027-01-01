"I am the address of a one-replica log whose port does not notice that another replica began a later term: my replica goes on as the leader that it was. So a test has the moment in which a voter has lost the lead and, back in it, is asked to propose what was evaluated before."
Class {
	#name : #TesseraStaleTermAddress,
	#superclass : #TesseraLogAddress,
	#kind : #value,
	#fields : [ #log ],
	#equalityKey : [ #log ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraStaleTermAddress class >> of: aLogReference [
	^ self basicNew setLog: aLogReference; complete
]

{ #category : #initialization }
TesseraStaleTermAddress >> setLog: aLogReference [
	log := aLogReference
]

{ #category : #ports }
TesseraStaleTermAddress >> newPort [
	^ TesseraStaleTermPort new setLog: log; yourself
]
