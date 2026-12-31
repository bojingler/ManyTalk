"The sun and four planets move by their gravity. Its size is the number of steps; the result is the energy of all
of them, to the last digit. Shows: arithmetic with floating-point numbers in the variables of objects.
Ported from NBody.som of ""Are We Fast Yet"", which goes back to the Computer Language Benchmarks Game: Copyright (c)
2008-2012 Isaac Gouy (BSD; LICENSES.md); contributed by Mark C. Lewis, modified by Chad Whipkey, ported to SOM by
Stefan Marr."
Class {
	#name : #AwfyNBody,
	#superclass : #AwfyBenchmark,
	#category : 'AWFY-Micro'
}

{ #category : #describing }
AwfyNBody class >> benchmarkName [
	^ 'NBody'
]

{ #category : #describing }
AwfyNBody class >> measuredSize [
	^ 250000
]

{ #category : #running }
AwfyNBody >> innerBenchmarkLoop: innerIterations [
	| system |
	system := AwfyNBodySystem new.
	1 to: innerIterations do: [ :i | system advance: 0.01 ].
	^ self verify: system energy for: innerIterations
]

{ #category : #running }
AwfyNBody >> verify: result for: innerIterations [
	innerIterations = 1 ifTrue: [ ^ result = -0.16907495402506745 ].
	innerIterations = 1000 ifTrue: [ ^ result = -0.169087605234606 ].
	innerIterations = 2500 ifTrue: [ ^ result = -0.16904494640912998 ].
	innerIterations = 6000 ifTrue: [ ^ result = -0.16906451438666262 ].
	innerIterations = 15000 ifTrue: [ ^ result = -0.169057006678299 ].
	innerIterations = 40000 ifTrue: [ ^ result = -0.16905240492390325 ].
	innerIterations = 100000 ifTrue: [ ^ result = -0.16907985939165887 ].
	innerIterations = 250000 ifTrue: [ ^ result = -0.1690859889909308 ].
	innerIterations = 600000 ifTrue: [ ^ result = -0.16909732952327347 ].
	innerIterations = 1500000 ifTrue: [ ^ result = -0.1690571525383204 ].
	innerIterations = 4000000 ifTrue: [ ^ result = -0.1690492626284344 ].
	innerIterations = 10000000 ifTrue: [ ^ result = -0.1690778416543499 ].
	innerIterations = 16000000 ifTrue: [ ^ result = -0.1690175726653723 ].
	^ self noResultFor: innerIterations found: result
]
