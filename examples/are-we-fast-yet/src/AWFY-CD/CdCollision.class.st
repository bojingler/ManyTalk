"Two aircraft that came too close, and where.
Ported from CD/Collision.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdCollision,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #aircraftA, #aircraftB, #position ],
	#category : 'AWFY-CD'
}

{ #category : #'instance creation' }
CdCollision class >> a: aCallSign b: anotherCallSign position: aVector3D [
	^ self basicNew initialize: aCallSign b: anotherCallSign position: aVector3D; complete
]

{ #category : #initialization }
CdCollision >> initialize: aCallSign b: anotherCallSign position: aVector3D [
	aircraftA := aCallSign.
	aircraftB := anotherCallSign.
	position := aVector3D
]

{ #category : #accessing }
CdCollision >> aircraftA [
	^ aircraftA
]

{ #category : #accessing }
CdCollision >> aircraftB [
	^ aircraftB
]

{ #category : #accessing }
CdCollision >> position [
	^ position
]
