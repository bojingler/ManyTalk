"Makes the frames of CD: pairs of aircraft that fly around each other in waves.
Ported from CD/Simulator.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdSimulator,
	#superclass : #IdentityObject,
	#instVars : [ #aircrafts ],
	#category : 'AWFY-CD'
}

{ #category : #initialization }
CdSimulator >> initialize: numAircrafts [
	aircrafts := SomVector new.
	0 to: numAircrafts - 1 do: [ :i | aircrafts append: (CdCallSign value: i) ]
]

{ #category : #simulating }
CdSimulator >> simulate: time [
	| frame |
	frame := SomVector new.
	0 to: aircrafts size - 2 by: 2 do: [ :i |
		frame append: (CdAircraft
			callsign: (aircrafts at: i + 1)
			position: (CdVector3D x: time y: time cos * 2.0 + (i * 3.0) z: 10.0)).
		frame append: (CdAircraft
			callsign: (aircrafts at: i + 2)
			position: (CdVector3D x: time y: time sin * 2.0 + (i * 3.0) z: 10.0)) ].
	^ frame
]
