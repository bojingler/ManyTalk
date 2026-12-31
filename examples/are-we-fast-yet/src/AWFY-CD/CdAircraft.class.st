"An aircraft in one frame: its name and where it is.
Ported from CD/Aircraft.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdAircraft,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #callsign, #position ],
	#category : 'AWFY-CD'
}

{ #category : #'instance creation' }
CdAircraft class >> callsign: aCallSign position: aVector3D [
	^ self basicNew initialize: aCallSign position: aVector3D; complete
]

{ #category : #initialization }
CdAircraft >> initialize: aCallSign position: aVector3D [
	callsign := aCallSign.
	position := aVector3D
]

{ #category : #accessing }
CdAircraft >> callsign [
	^ callsign
]

{ #category : #accessing }
CdAircraft >> position [
	^ position
]
