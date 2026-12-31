"A hundred balls move in a box for fifty steps. The result is how often one bounced. Shows: sends to small objects,
and their variables.
Ported from Bounce.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyBounce,
	#superclass : #AwfyBenchmark,
	#category : 'AWFY-Micro'
}

{ #category : #describing }
AwfyBounce class >> benchmarkName [
	^ 'Bounce'
]

{ #category : #describing }
AwfyBounce class >> measuredSize [
	^ 1500
]

{ #category : #running }
AwfyBounce >> benchmark [
	| random ballCount balls var bounces |
	random := SomRandom new.
	ballCount := 100.
	bounces := 0.
	balls := Array new: ballCount.
	1 to: ballCount do: [ :i | balls at: i put: (AwfyBall new initialize: random) ].
	1 to: 50 do: [ :i |
		balls do: [ :ball | ball bounce ifTrue: [ bounces := bounces + 1 ] ] ].
	^ bounces
]

{ #category : #running }
AwfyBounce >> verifyResult: result [
	^ result = 1331
]
