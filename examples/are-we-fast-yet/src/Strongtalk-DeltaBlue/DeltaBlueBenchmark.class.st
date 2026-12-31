"Two tests of the solver, both of the given size: a chain of variables that must all be equal, and pairs of
variables of which one is the other scaled and moved. Shows: sends to objects of several classes, and lists.
The tests are chainTest: and projectionTest: of Planner.dlt in Sun's Strongtalk release (BSD; LICENSES.md); they
check every variable."
Class {
	#name : #DeltaBlueBenchmark,
	#superclass : #AwfyBenchmark,
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #describing }
DeltaBlueBenchmark class >> benchmarkName [
	^ 'DeltaBlue'
]

{ #category : #describing }
DeltaBlueBenchmark class >> measuredSize [
	^ 12000
]

{ #category : #running }
DeltaBlueBenchmark >> innerBenchmarkLoop: innerIterations [
	DbPlanner chainTest: innerIterations.
	DbPlanner projectionTest: innerIterations.
	^ true
]
