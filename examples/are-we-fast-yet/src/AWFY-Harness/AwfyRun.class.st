"One program run a number of times, each run timed. The lines it prints are those of ""Are We Fast Yet"", which its
tool ReBench reads (the adapter RebenchLog).
Ported from Run.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyRun,
	#superclass : #IdentityObject,
	#instVars : [ #benchmark, #numIterations, #innerIterations, #total ],
	#category : 'AWFY-Harness'
}

{ #category : #initialization }
AwfyRun >> initialize: aBenchmarkClass [
	benchmark := aBenchmarkClass.
	total := 0.
	numIterations := 1.
	innerIterations := 1
]

{ #category : #accessing }
AwfyRun >> numIterations: aNumber [
	numIterations := aNumber
]

{ #category : #accessing }
AwfyRun >> innerIterations: aNumber [
	innerIterations := aNumber
]

{ #category : #accessing }
AwfyRun >> total [
	^ total
]

{ #category : #running }
AwfyRun >> runBenchmark [
	Transcript show: 'Starting ' , benchmark benchmarkName , ' benchmark ... '; cr.
	self doRuns: benchmark new.
	self reportBenchmark.
	Transcript cr
]

{ #category : #running }
AwfyRun >> doRuns: aBenchmark [
	1 to: numIterations do: [ :i | self measure: aBenchmark ]
]

{ #category : #running }
AwfyRun >> measure: aBenchmark [
	| startTime endTime runTime |
	startTime := SystemClock continuousMicros.
	(aBenchmark innerBenchmarkLoop: innerIterations)
		ifFalse: [ self error: 'Benchmark failed with incorrect result' ].
	endTime := SystemClock continuousMicros.
	runTime := endTime - startTime.
	self printResult: runTime.
	total := total + runTime
]

{ #category : #printing }
AwfyRun >> printResult: runTime [
	Transcript show: benchmark benchmarkName , ': iterations=1 runtime: ' , runTime printString , 'us'; cr
]

{ #category : #printing }
AwfyRun >> reportBenchmark [
	Transcript
		show: benchmark benchmarkName , ': iterations=' , numIterations printString
			, ' average: ' , (total // numIterations) printString
			, 'us total: ' , total printString , 'us';
		cr
]

{ #category : #printing }
AwfyRun >> printTotal [
	Transcript show: 'Total Runtime: ' , total printString , 'us'; cr
]
