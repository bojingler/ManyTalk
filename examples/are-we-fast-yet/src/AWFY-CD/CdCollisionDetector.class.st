"Finds in each frame the aircraft that come too close to each other. The plane is divided into squares, so that only
aircraft that meet in one square are compared. state holds where each aircraft was in the last frame.
Ported from CD/CollisionDetector.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdCollisionDetector,
	#superclass : #IdentityObject,
	#instVars : [ #state ],
	#category : 'AWFY-CD'
}

{ #category : #initialization }
CdCollisionDetector >> initialize [
	state := CdRedBlackTree new
]

{ #category : #detecting }
CdCollisionDetector >> handleNewFrame: frame [
	"Answer the collisions between the last frame and this one."
	| motions seen toRemove allReduced collisions |
	motions := SomVector new.
	seen := CdRedBlackTree new.
	frame forEach: [ :aircraft |
		| var oldPosition newPosition |
		oldPosition := state at: aircraft callsign put: aircraft position.
		newPosition := aircraft position.
		seen at: aircraft callsign put: true.
		"An aircraft that is new counts as one that stood still."
		oldPosition isNil ifTrue: [ oldPosition := newPosition ].
		motions append: (CdMotion callsign: aircraft callsign old: oldPosition new: newPosition) ].
	"Forget the aircraft that are gone."
	toRemove := SomVector new.
	state forEach: [ :entry |
		(seen at: entry key) isNil ifTrue: [ toRemove append: entry key ] ].
	toRemove forEach: [ :callsign | state remove: callsign ].
	allReduced := self reduceCollisionSet: motions.
	collisions := SomVector new.
	allReduced forEach: [ :reduced |
		1 to: reduced size do: [ :i |
			| motion1 |
			motion1 := reduced at: i.
			i + 1 to: reduced size do: [ :j |
				| motion2 collision |
				motion2 := reduced at: j.
				collision := motion1 findIntersection: motion2.
				collision notNil ifTrue: [
					collisions append: (CdCollision
						a: motion1 callsign
						b: motion2 callsign
						position: collision) ] ] ] ].
	^ collisions
]

{ #category : #private }
CdCollisionDetector >> isInVoxel: voxel motion: motion [
	"Whether motion touches the square at voxel, the radius included."
	| init fin v_s r v_x x0 xv v_y y0 yv var low_x var high_x var low_y var high_y |
	(voxel x > CdConstants maxX or: [
		voxel x < CdConstants minX or: [
			voxel y > CdConstants maxY or: [ voxel y < CdConstants minY ] ] ]) ifTrue: [ ^ false ].
	init := motion posOne.
	fin := motion posTwo.
	v_s := CdConstants goodVoxelSize.
	r := CdConstants proximityRadius / 2.0.
	v_x := voxel x.
	x0 := init x.
	xv := fin x - init x.
	v_y := voxel y.
	y0 := init y.
	yv := fin y - init y.
	"A division by zero is infinite, as IEEE 754 has it."
	xv = 0.0
		ifTrue: [
			low_x := Float infinity.
			high_x := Float infinity ]
		ifFalse: [
			low_x := v_x - r - x0 / xv.
			high_x := v_x + v_s + r - x0 / xv ].
	xv < 0.0 ifTrue: [
		| temporary |
		temporary := low_x.
		low_x := high_x.
		high_x := temporary ].
	yv = 0.0
		ifTrue: [
			low_y := Float infinity.
			high_y := Float infinity ]
		ifFalse: [
			low_y := v_y - r - y0 / yv.
			high_y := v_y + v_s + r - y0 / yv ].
	yv < 0.0 ifTrue: [
		| temporary |
		temporary := low_y.
		low_y := high_y.
		high_y := temporary ].
	^ (((xv = 0.0 and: [ v_x <= (x0 + r) and: [ x0 - r <= (v_x + v_s) ] ]) "no motion in x" or: [
		(low_x <= 1.0 and: [ 1.0 <= high_x ]) or: [
			(low_x <= 0.0 and: [ 0.0 <= high_x ]) or: [ 0.0 <= low_x and: [ high_x <= 1.0 ] ] ] ]) and: [
		(yv = 0.0 and: [ v_y <= (y0 + r) and: [ y0 - r <= (v_y + v_s) ] ]) "no motion in y" or: [
			(low_y <= 1.0 and: [ 1.0 <= high_y ]) or: [
				(low_y <= 0.0 and: [ 0.0 <= high_y ]) or: [ 0.0 <= low_y and: [ high_y <= 1.0 ] ] ] ] ]) and: [
		xv = 0.0 or: [
			yv = 0.0 "no motion in x or y or both" or: [
				(low_y <= high_x and: [ high_x <= high_y ]) or: [
					(low_y <= low_x and: [ low_x <= high_y ]) or: [
						low_x <= low_y and: [ high_y <= high_x ] ] ] ] ] ]
]

{ #category : #private }
CdCollisionDetector >> put: motion and: voxel into: voxelMap [
	| var motions |
	motions := voxelMap at: voxel.
	motions isNil ifTrue: [
		motions := SomVector new.
		voxelMap at: voxel put: motions ].
	motions append: motion
]

{ #category : #private }
CdCollisionDetector >> recurse: voxelMap seen: seen voxel: nextVoxel motion: motion [
	"Enter motion for the square at nextVoxel and, from there on, for every neighbour that it touches."
	(self isInVoxel: nextVoxel motion: motion) ifFalse: [ ^ self ].
	(seen at: nextVoxel put: true) = true ifTrue: [ ^ self ].
	self put: motion and: nextVoxel into: voxelMap.
	self recurse: voxelMap seen: seen voxel: (nextVoxel minus: CdConstants horizontal) motion: motion.
	self recurse: voxelMap seen: seen voxel: (nextVoxel plus: CdConstants horizontal) motion: motion.
	self recurse: voxelMap seen: seen voxel: (nextVoxel minus: CdConstants vertical) motion: motion.
	self recurse: voxelMap seen: seen voxel: (nextVoxel plus: CdConstants vertical) motion: motion.
	self recurse: voxelMap seen: seen voxel: ((nextVoxel minus: CdConstants horizontal) minus: CdConstants vertical) motion: motion.
	self recurse: voxelMap seen: seen voxel: ((nextVoxel minus: CdConstants horizontal) plus: CdConstants vertical) motion: motion.
	self recurse: voxelMap seen: seen voxel: ((nextVoxel plus: CdConstants horizontal) minus: CdConstants vertical) motion: motion.
	self recurse: voxelMap seen: seen voxel: ((nextVoxel plus: CdConstants horizontal) plus: CdConstants vertical) motion: motion
]

{ #category : #private }
CdCollisionDetector >> reduceCollisionSet: motions [
	"Answer the lists of motions that touch one square together."
	| voxelMap result |
	voxelMap := CdRedBlackTree new.
	motions forEach: [ :motion | self draw: motion on: voxelMap ].
	result := SomVector new.
	voxelMap forEach: [ :entry |
		entry value size > 1 ifTrue: [ result append: entry value ] ].
	^ result
]

{ #category : #private }
CdCollisionDetector >> voxelHash: position [
	"Answer the corner of the square in which position lies."
	| xDiv yDiv var x var y |
	xDiv := (position x / CdConstants goodVoxelSize) truncated.
	yDiv := (position y / CdConstants goodVoxelSize) truncated.
	x := CdConstants goodVoxelSize * xDiv.
	y := CdConstants goodVoxelSize * yDiv.
	position x < 0 ifTrue: [ x := x - CdConstants goodVoxelSize ].
	position y < 0 ifTrue: [ y := y - CdConstants goodVoxelSize ].
	^ CdVector2D x: x y: y
]

{ #category : #private }
CdCollisionDetector >> draw: motion on: voxelMap [
	| seen |
	seen := CdRedBlackTree new.
	self recurse: voxelMap seen: seen voxel: (self voxelHash: motion posOne) motion: motion
]
