"A fixture of Tessera-Objects-Tests: a remote object holding a name."
Class {
	#name : #TesseraSupplierFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'name' ],
	#category : 'Tessera-Objects-Tests'
}

{ #category : #accessing }
TesseraSupplierFixture >> name [
	^ name
]

{ #category : #accessing }
TesseraSupplierFixture >> name: aString [
	name := aString
]
