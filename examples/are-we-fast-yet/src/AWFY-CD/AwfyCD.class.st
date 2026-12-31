"Aircraft fly for 200 frames, and in each the pairs that come too close are found. The size is the number of
aircraft, the result the number of such pairs. Shows: a program with many small objects, a search tree, and
floating-point numbers.
Ported from CD/CD.som of ""Are We Fast Yet"": Copyright (c) 2001-2010 Purdue University, Copyright (C) 2015 Apple
Inc. (BSD; LICENSES.md)."
Class {
	#name : #AwfyCD,
	#superclass : #AwfyBenchmark,
	#category : 'AWFY-CD'
}

{ #category : #describing }
AwfyCD class >> benchmarkName [
	^ 'CD'
]

{ #category : #describing }
AwfyCD class >> measuredSize [
	^ 250
]

{ #category : #running }
AwfyCD >> innerBenchmarkLoop: innerIterations [
	^ self verify: (self benchmark: innerIterations) resultFor: innerIterations
]

{ #category : #running }
AwfyCD >> benchmark: numAircrafts [
	| numFrames simulator detector var actualCollisions |
	numFrames := 200.
	simulator := CdSimulator new initialize: numAircrafts.
	detector := CdCollisionDetector new.
	actualCollisions := 0.
	0 to: numFrames - 1 do: [ :i |
		| time collisions |
		time := i / 10.0.
		collisions := detector handleNewFrame: (simulator simulate: time).
		actualCollisions := actualCollisions + collisions size ].
	^ actualCollisions
]

{ #category : #running }
AwfyCD >> verify: actualCollisions resultFor: numAircrafts [
	numAircrafts = 1000 ifTrue: [ ^ actualCollisions = 14484 ].
	numAircrafts = 500 ifTrue: [ ^ actualCollisions = 14484 ].
	numAircrafts = 250 ifTrue: [ ^ actualCollisions = 10830 ].
	numAircrafts = 200 ifTrue: [ ^ actualCollisions = 8655 ].
	numAircrafts = 100 ifTrue: [ ^ actualCollisions = 4305 ].
	numAircrafts = 10 ifTrue: [ ^ actualCollisions = 390 ].
	numAircrafts = 2 ifTrue: [ ^ actualCollisions = 42 ].
	^ self noResultFor: numAircrafts found: actualCollisions
]
