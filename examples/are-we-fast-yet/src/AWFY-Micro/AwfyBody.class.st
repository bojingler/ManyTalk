"A body of NBody: where it is, how it moves, and its mass.
Ported from NBody/Body.som of ""Are We Fast Yet"": Copyright (c) 2008-2012 Isaac Gouy (BSD; LICENSES.md)."
Class {
	#name : #AwfyBody,
	#superclass : #IdentityObject,
	#instVars : [ #x, #y, #z, #vx, #vy, #vz, #mass ],
	#classVars : [ 'SolarMass' ],
	#category : 'AWFY-Micro'
}

{ #category : #'class initialization' }
AwfyBody class >> initialize [
	SolarMass := 4 * self pi * self pi
]

{ #category : #constants }
AwfyBody class >> pi [
	^ 3.141592653589793
]

{ #category : #constants }
AwfyBody class >> solarMass [
	^ SolarMass
]

{ #category : #constants }
AwfyBody class >> daysPerYear [
	^ 365.24
]

{ #category : #'instance creation' }
AwfyBody class >> sun [
	^ self new
		initializeX: 0.0
		y: 0.0
		z: 0.0
		vx: 0.0
		vy: 0.0
		vz: 0.0
		mass: 1.0
]

{ #category : #'instance creation' }
AwfyBody class >> jupiter [
	^ self new
		initializeX: 4.8414314424647209
		y: -1.16032004402742839
		z: -0.103622044471123109
		vx: 0.00166007664274403694
		vy: 0.00769901118419740425
		vz: -0.0000690460016972063023
		mass: 0.000954791938424326609
]

{ #category : #'instance creation' }
AwfyBody class >> saturn [
	^ self new
		initializeX: 8.34336671824457987
		y: 4.12479856412430479
		z: -0.403523417114321381
		vx: -0.00276742510726862411
		vy: 0.00499852801234917238
		vz: 0.0000230417297573763929
		mass: 0.000285885980666130812
]

{ #category : #'instance creation' }
AwfyBody class >> uranus [
	^ self new
		initializeX: 12.894369562139131
		y: -15.1111514016986312
		z: -0.223307578892655734
		vx: 0.00296460137564761618
		vy: 0.0023784717395948095
		vz: -0.0000296589568540237556
		mass: 0.0000436624404335156298
]

{ #category : #'instance creation' }
AwfyBody class >> neptune [
	^ self new
		initializeX: 15.3796971148509165
		y: -25.9193146099879641
		z: 0.179258772950371181
		vx: 0.00268067772490389322
		vy: 0.00162824170038242295
		vz: -0.000095159225451971587
		mass: 0.0000515138902046611451
]

{ #category : #initialization }
AwfyBody >> initializeX: anX y: aY z: aZ vx: aVX vy: aVY vz: aVZ mass: aMass [
	x := anX.
	y := aY.
	z := aZ.
	vx := aVX * AwfyBody daysPerYear.
	vy := aVY * AwfyBody daysPerYear.
	vz := aVZ * AwfyBody daysPerYear.
	mass := aMass * AwfyBody solarMass
]

{ #category : #moving }
AwfyBody >> offsetMomentumX: px y: py z: pz [
	vx := 0.0 - (px / AwfyBody solarMass).
	vy := 0.0 - (py / AwfyBody solarMass).
	vz := 0.0 - (pz / AwfyBody solarMass)
]

{ #category : #accessing }
AwfyBody >> x [
	^ x
]

{ #category : #accessing }
AwfyBody >> x: aNumber [
	x := aNumber
]

{ #category : #accessing }
AwfyBody >> y [
	^ y
]

{ #category : #accessing }
AwfyBody >> y: aNumber [
	y := aNumber
]

{ #category : #accessing }
AwfyBody >> z [
	^ z
]

{ #category : #accessing }
AwfyBody >> z: aNumber [
	z := aNumber
]

{ #category : #accessing }
AwfyBody >> vx [
	^ vx
]

{ #category : #accessing }
AwfyBody >> vx: aNumber [
	vx := aNumber
]

{ #category : #accessing }
AwfyBody >> vy [
	^ vy
]

{ #category : #accessing }
AwfyBody >> vy: aNumber [
	vy := aNumber
]

{ #category : #accessing }
AwfyBody >> vz [
	^ vz
]

{ #category : #accessing }
AwfyBody >> vz: aNumber [
	vz := aNumber
]

{ #category : #accessing }
AwfyBody >> mass [
	^ mass
]
