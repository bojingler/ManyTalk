"Builds a control flow graph of 5213 blocks and looks for its loops, over and over. The size is the number of
searches in one structure; 51 more follow. The result is the number of loops, and of blocks. Shows: a program with
many collections, whose objects point to each other in every direction.
Changed from Havlak/Havlak.som of ""Are We Fast Yet"": Copyright 2011 Google Inc. (Apache License 2.0; LICENSES.md)."
Class {
	#name : #AwfyHavlak,
	#superclass : #AwfyBenchmark,
	#category : 'AWFY-Havlak'
}

{ #category : #describing }
AwfyHavlak class >> benchmarkName [
	^ 'Havlak'
]

{ #category : #describing }
AwfyHavlak class >> measuredSize [
	^ 1500
]

{ #category : #running }
AwfyHavlak >> innerBenchmarkLoop: innerIterations [
	^ self
		verifyResult: (HavlakLoopTesterApp new main: innerIterations loop: 50 p: 10 p: 10 p: 5)
		iterations: innerIterations
]

{ #category : #running }
AwfyHavlak >> verifyResult: result iterations: innerIterations [
	innerIterations = 15000 ifTrue: [ ^ (result at: 1) = 46602 and: [ (result at: 2) = 5213 ] ].
	innerIterations = 1500 ifTrue: [ ^ (result at: 1) = 6102 and: [ (result at: 2) = 5213 ] ].
	innerIterations = 150 ifTrue: [ ^ (result at: 1) = 2052 and: [ (result at: 2) = 5213 ] ].
	innerIterations = 15 ifTrue: [ ^ (result at: 1) = 1647 and: [ (result at: 2) = 5213 ] ].
	innerIterations = 1 ifTrue: [ ^ (result at: 1) = 1605 and: [ (result at: 2) = 5213 ] ].
	^ self noResultFor: innerIterations found: result
]
