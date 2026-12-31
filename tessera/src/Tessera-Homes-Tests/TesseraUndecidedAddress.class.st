"Where a replica finds a TesseraUndecidedPort."
Class {
	#name : #TesseraUndecidedAddress,
	#superclass : #TesseraLogAddress,
	#kind : #value,
	#fields : [ #log, #decided, #follows ],
	#equalityKey : [ #decided, #follows ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraUndecidedAddress class >> log: aReference decided: anIndex [
	"A leader's that knows the log to be committed through anIndex."
	^ self basicNew setLog: aReference decided: anIndex follows: false; complete
]

{ #category : #'instance creation' }
TesseraUndecidedAddress class >> log: aReference following: anIndex [
	"A follower's that knows the log to be committed through anIndex."
	^ self basicNew setLog: aReference decided: anIndex follows: true; complete
]

{ #category : #initialization }
TesseraUndecidedAddress >> setLog: aReference decided: anIndex follows: aBoolean [
	log := aReference.
	decided := anIndex.
	follows := aBoolean
]

{ #category : #ports }
TesseraUndecidedAddress >> newPort [
	^ (TesseraUndecidedPort on: log) decided: decided follows: follows; yourself
]
