"I stand in for the port of a home that only judges what suppliers answer (TesseraSupplierTest; TM7's slice 7i): I place every home in group 3, as a static directory does, and do nothing else."
Class {
	#name : #TesseraPlacingLog,
	#superclass : #TesseraLogAddress,
	#kind : #value,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraPlacingLog class >> new [
	^ self basicNew complete
]

{ #category : #homes }
TesseraPlacingLog >> groupOf: aHome [
	^ 3
]

{ #category : #ports }
TesseraPlacingLog >> newPort [
	^ self
]
