"A ball of Bounce: where it is, and how far it moves at each step.
Ported from Ball.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyBall,
	#superclass : #IdentityObject,
	#instVars : [ #x, #y, #xVel, #yVel ],
	#category : 'AWFY-Micro'
}

{ #category : #initialization }
AwfyBall >> initialize: random [
	x := random next \\ 500.
	y := random next \\ 500.
	xVel := random next \\ 300 - 150.
	yVel := random next \\ 300 - 150
]

{ #category : #moving }
AwfyBall >> bounce [
	"Move one step. Answer whether I met a wall."
	| xLimit yLimit var bounced |
	xLimit := 500.
	yLimit := 500.
	bounced := false.
	x := x + xVel.
	y := y + yVel.
	x > xLimit ifTrue: [
		x := xLimit.
		xVel := 0 - xVel abs.
		bounced := true ].
	x < 0 ifTrue: [
		x := 0.
		xVel := xVel abs.
		bounced := true ].
	y > yLimit ifTrue: [
		y := yLimit.
		yVel := 0 - yVel abs.
		bounced := true ].
	y < 0 ifTrue: [
		y := 0.
		yVel := yVel abs.
		bounced := true ].
	^ bounced
]
