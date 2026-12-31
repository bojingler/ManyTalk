"The sun and four planets of NBody.
Ported from NBody/NBodySystem.som of ""Are We Fast Yet"": Copyright (c) 2008-2012 Isaac Gouy (BSD; LICENSES.md)."
Class {
	#name : #AwfyNBodySystem,
	#superclass : #IdentityObject,
	#instVars : [ #bodies ],
	#category : 'AWFY-Micro'
}

{ #category : #initialization }
AwfyNBodySystem >> initialize [
	bodies := self createBodies
]

{ #category : #initialization }
AwfyNBodySystem >> createBodies [
	| newBodies var px var py var pz |
	newBodies := Array new: 5.
	newBodies at: 1 put: AwfyBody sun.
	newBodies at: 2 put: AwfyBody jupiter.
	newBodies at: 3 put: AwfyBody saturn.
	newBodies at: 4 put: AwfyBody uranus.
	newBodies at: 5 put: AwfyBody neptune.
	px := 0.0.
	py := 0.0.
	pz := 0.0.
	newBodies do: [ :body |
		px := px + (body vx * body mass).
		py := py + (body vy * body mass).
		pz := pz + (body vz * body mass) ].
	(newBodies at: 1) offsetMomentumX: px y: py z: pz.
	^ newBodies
]

{ #category : #moving }
AwfyNBodySystem >> advance: dt [
	1 to: bodies size do: [ :i |
		| iBody |
		iBody := bodies at: i.
		i + 1 to: bodies size do: [ :j |
			| jBody dx dy dz dSquared distance mag |
			jBody := bodies at: j.
			dx := iBody x - jBody x.
			dy := iBody y - jBody y.
			dz := iBody z - jBody z.
			dSquared := dx * dx + (dy * dy) + (dz * dz).
			distance := dSquared sqrt.
			mag := dt / (dSquared * distance).
			iBody vx: iBody vx - (dx * jBody mass * mag).
			iBody vy: iBody vy - (dy * jBody mass * mag).
			iBody vz: iBody vz - (dz * jBody mass * mag).
			jBody vx: jBody vx + (dx * iBody mass * mag).
			jBody vy: jBody vy + (dy * iBody mass * mag).
			jBody vz: jBody vz + (dz * iBody mass * mag) ] ].
	bodies do: [ :body |
		body x: body x + (dt * body vx).
		body y: body y + (dt * body vy).
		body z: body z + (dt * body vz) ]
]

{ #category : #measuring }
AwfyNBodySystem >> energy [
	| var e |
	e := 0.0.
	1 to: bodies size do: [ :i |
		| iBody |
		iBody := bodies at: i.
		e := e + (0.5 * iBody mass
			* (iBody vx * iBody vx + (iBody vy * iBody vy) + (iBody vz * iBody vz))).
		i + 1 to: bodies size do: [ :j |
			| jBody dx dy dz distance |
			jBody := bodies at: j.
			dx := iBody x - jBody x.
			dy := iBody y - jBody y.
			dz := iBody z - jBody z.
			distance := (dx * dx + (dy * dy) + (dz * dz)) sqrt.
			e := e - (iBody mass * jBody mass / distance) ] ].
	^ e
]
