"The way of an aircraft from one frame to the next.
Ported from CD/Motion.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdMotion,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #callsign, #posOne, #posTwo ],
	#category : 'AWFY-CD'
}

{ #category : #'instance creation' }
CdMotion class >> callsign: aCallSign old: aVector3D new: anotherVector3D [
	^ self basicNew initialize: aCallSign old: aVector3D new: anotherVector3D; complete
]

{ #category : #initialization }
CdMotion >> initialize: aCallSign old: aVector3D new: anotherVector3D [
	callsign := aCallSign.
	posOne := aVector3D.
	posTwo := anotherVector3D
]

{ #category : #accessing }
CdMotion >> callsign [
	^ callsign
]

{ #category : #accessing }
CdMotion >> posOne [
	^ posOne
]

{ #category : #accessing }
CdMotion >> posTwo [
	^ posTwo
]

{ #category : #accessing }
CdMotion >> delta [
	^ posTwo minus: posOne
]

{ #category : #intersecting }
CdMotion >> findIntersection: other [
	"Answer where the two aircraft are when they come closer than the radius, or nil. Both fly at constant speed from
	their old position to their new one; v runs from 0 to 1 between them. With P1 = I1 + v V1 and P2 = I2 + v V2, the
	distance is the radius r where 0 = c + b v + a v^2, and
		a = (V2 - V1) . (V2 - V1)
		b = 2 (I1 - I2) . (V1 - V2)
		c = (I2 - I1) . (I2 - I1) - r^2."
	| init1 init2 vec1 vec2 radius a distance |
	init1 := posOne.
	init2 := other posOne.
	vec1 := self delta.
	vec2 := other delta.
	radius := CdConstants proximityRadius.
	a := (vec2 minus: vec1) squaredMagnitude.
	a ~= 0.0 ifTrue: [
		| b c discr v1 v2 |
		b := 2.0 * ((init1 minus: init2) dot: (vec1 minus: vec2)).
		c := 0.0 - radius * radius + (init2 minus: init1) squaredMagnitude.
		discr := b * b - (4.0 * a * c).
		discr < 0.0 ifTrue: [ ^ nil ].
		v1 := 0.0 - b - discr sqrt / (2.0 * a).
		v2 := 0.0 - b + discr sqrt / (2.0 * a).
		(v1 <= v2 and: [
			(v1 <= 1.0 and: [ 1.0 <= v2 ]) or: [
				(v1 <= 0.0 and: [ 0.0 <= v2 ]) or: [ 0.0 <= v1 and: [ v2 <= 1.0 ] ] ] ]) ifTrue: [
			"If they were too close already when the frame began, report where they were then, else the moment at which
			they came too close."
			| v result1 result2 result |
			v := v1 <= 0.0 ifTrue: [ 0.0 ] ifFalse: [ v1 ].
			result1 := init1 plus: (vec1 times: v).
			result2 := init2 plus: (vec2 times: v).
			result := (result1 plus: result2) times: 0.5.
			(result x >= CdConstants minX and: [
				result x <= CdConstants maxX and: [
					result y >= CdConstants minY and: [
						result y <= CdConstants maxY and: [
							result z >= CdConstants minZ and: [ result z <= CdConstants maxZ ] ] ] ] ])
				ifTrue: [ ^ result ] ].
		^ nil ].
	"Both fly in parallel at one speed, or not at all: their distance never changes."
	distance := (init2 minus: init1) magnitude.
	distance <= radius ifTrue: [ ^ (init1 plus: init2) times: 0.5 ].
	^ nil
]
