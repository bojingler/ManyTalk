"I carry the making of a remote object from the application's code to the turn that runs it (TESSERA §1.1.1; ADR-T01 B.4): TesseraObject class >> basicNew asks the turn with me, and the home answers a new instance of instanceClass that has its next OID from the start (TesseraHome >> newObjectOf:in:), so that the object's identityHash is the same in this turn, at the home afterwards and through its stand-ins. nil where no turn runs, and in a query, which publishes nothing: the object is an ordinary one then."
Class {
	#name : #TesseraNewObject,
	#superclass : #IdentityObject,
	#instVars : [ 'instanceClass' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraNewObject class >> of: aClass [
	^ self new setInstanceClass: aClass
]

{ #category : #accessing }
TesseraNewObject >> instanceClass [
	^ instanceClass
]

{ #category : #asking }
TesseraNewObject >> outsideTurn [
	^ nil
]

{ #category : #initialization }
TesseraNewObject >> setInstanceClass: aClass [
	instanceClass := aClass
]
