"A program to measure. A subclass answers benchmark, the work of one run, and verifyResult:, whether its result is
right; one whose size is not a number of repetitions overrides innerBenchmarkLoop:. Its class side says under
which name the harness finds it, and with which size ""Are We Fast Yet"" measures it.
Ported from Benchmark.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyBenchmark,
	#superclass : #IdentityObject,
	#category : 'AWFY-Core'
}

{ #category : #describing }
AwfyBenchmark class >> benchmarkName [
	"The program's name in ""Are We Fast Yet""."
	^ self subclassResponsibility
]

{ #category : #describing }
AwfyBenchmark class >> measuredSize [
	"The size with which ""Are We Fast Yet"" measures the program (its rebench.conf)."
	^ self subclassResponsibility
]

{ #category : #running }
AwfyBenchmark >> innerBenchmarkLoop: innerIterations [
	"Run the program innerIterations times. Answer whether every result was right."
	1 to: innerIterations do: [ :i |
		(self verifyResult: self benchmark) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #running }
AwfyBenchmark >> benchmark [
	^ self subclassResponsibility
]

{ #category : #running }
AwfyBenchmark >> verifyResult: result [
	^ self subclassResponsibility
]

{ #category : #private }
AwfyBenchmark >> noResultFor: aSize found: result [
	"There is no known result to compare with: say so, and answer false."
	Transcript show: 'No verification result for ' , aSize printString , ' found'; cr.
	Transcript show: 'Result is: ' , result printString; cr.
	^ false
]
