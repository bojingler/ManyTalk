"Where every measurement begins: AwfyHarness run: 'Queens 10 1000' runs Queens ten times, each time with the size
1000, and prints how long each took. Without the numbers it runs once, with the size 1.
Ported from Harness.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyHarness,
	#superclass : #IdentityObject,
	#category : 'AWFY-Harness'
}

{ #category : #programs }
AwfyHarness class >> benchmarks [
	"The programs, in the order of ""Are We Fast Yet""'s own list."
	^ {
		DeltaBlueBenchmark.
		RichardsBenchmark.
		AwfyJson.
		AwfyCD.
		AwfyHavlak.
		AwfyBounce.
		AwfyList.
		AwfyMandelbrot.
		AwfyNBody.
		AwfyPermute.
		AwfyQueens.
		AwfySieve.
		AwfyStorage.
		AwfyTowers }
]

{ #category : #programs }
AwfyHarness class >> benchmarkNamed: aString [
	^ self benchmarks
		detect: [ :each | each benchmarkName = aString ]
		ifNone: [ self error: 'There is no program ' , aString printString , '. There are: ' , self names ]
]

{ #category : #programs }
AwfyHarness class >> names [
	^ self benchmarks inject: '' into: [ :text :each |
		text isEmpty ifTrue: [ each benchmarkName ] ifFalse: [ text , ', ' , each benchmarkName ] ]
]

{ #category : #running }
AwfyHarness class >> run: aString [
	"aString holds a program's name, how often to run it and its size. Answer the time of all runs, in microseconds."
	| words run |
	words := aString substrings.
	words isEmpty ifTrue: [ ^ self error: 'Say which program to run. There are: ' , self names ].
	run := AwfyRun new initialize: (self benchmarkNamed: words first).
	words size > 1 ifTrue: [ run numIterations: (words at: 2) asInteger ].
	words size > 2 ifTrue: [ run innerIterations: (words at: 3) asInteger ].
	run runBenchmark.
	run printTotal.
	^ run total
]
