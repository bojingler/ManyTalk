"I carry the question which object a reference made in the code of a turn is (ADR-T01 D.4; TesseraObject class >> objectOfStandIn:): RemoteStandIn class >> for:oid:timeline: made standIn, and the turn answers the object of its own home that standIn names (TesseraHome >> objectNamedBy:), or standIn for any other. Where no turn runs, it is standIn."
Class {
	#name : #TesseraNamedObject,
	#superclass : #IdentityObject,
	#instVars : [ 'standIn' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraNamedObject class >> of: aStandIn [
	^ self new setStandIn: aStandIn
]

{ #category : #asking }
TesseraNamedObject >> outsideTurn [
	^ standIn
]

{ #category : #accessing }
TesseraNamedObject >> standIn [
	^ standIn
]

{ #category : #initialization }
TesseraNamedObject >> setStandIn: aStandIn [
	standIn := aStandIn
]
