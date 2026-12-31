"Runs each program with a small size, and checks the result as the program itself does. What the programs don't reach
in the code they bring along, removing from the search tree and errors in a JSON text, has tests of its own."
Class {
	#name : #AwfyTest,
	#superclass : #TestCase,
	#category : 'AWFY-Tests'
}

{ #category : #programs }
AwfyTest >> testBounce [
	self assert: (AwfyBounce new innerBenchmarkLoop: 2)
]

{ #category : #programs }
AwfyTest >> testCD [
	self assert: (AwfyCD new innerBenchmarkLoop: 2)
]

{ #category : #programs }
AwfyTest >> testDeltaBlue [
	self assert: (DeltaBlueBenchmark new innerBenchmarkLoop: 100)
]

{ #category : #programs }
AwfyTest >> testHavlak [
	"Two searches instead of 52: the number of loops doesn't depend on the others."
	| result |
	result := HavlakLoopTesterApp new main: 1 loop: 0 p: 10 p: 10 p: 5.
	self assert: result equals: (Array with: 1605 with: 5213)
]

{ #category : #programs }
AwfyTest >> testJson [
	self assert: (AwfyJson new innerBenchmarkLoop: 1)
]

{ #category : #programs }
AwfyTest >> testList [
	self assert: (AwfyList new innerBenchmarkLoop: 1)
]

{ #category : #programs }
AwfyTest >> testMandelbrot [
	self assert: (AwfyMandelbrot new innerBenchmarkLoop: 30)
]

{ #category : #programs }
AwfyTest >> testNBody [
	self assert: (AwfyNBody new innerBenchmarkLoop: 1).
	self assert: (AwfyNBody new innerBenchmarkLoop: 1000)
]

{ #category : #programs }
AwfyTest >> testPermute [
	self assert: (AwfyPermute new innerBenchmarkLoop: 2)
]

{ #category : #programs }
AwfyTest >> testQueens [
	self assert: (AwfyQueens new innerBenchmarkLoop: 2)
]

{ #category : #programs }
AwfyTest >> testRichards [
	self assert: (RichardsBenchmark new innerBenchmarkLoop: 1)
]

{ #category : #programs }
AwfyTest >> testSieve [
	self assert: (AwfySieve new innerBenchmarkLoop: 2)
]

{ #category : #programs }
AwfyTest >> testStorage [
	self assert: (AwfyStorage new innerBenchmarkLoop: 2)
]

{ #category : #programs }
AwfyTest >> testTowers [
	self assert: (AwfyTowers new innerBenchmarkLoop: 1)
]

{ #category : #programs }
AwfyTest >> testAWrongResultIsNoticed [
	self deny: (AwfySieve new verifyResult: 668).
	self deny: (AwfyMandelbrot new verify: 129 inner: 1)
]

{ #category : #harness }
AwfyTest >> testTheHarnessKnowsEveryProgram [
	self assert: AwfyHarness benchmarks size equals: 14.
	self assert: (AwfyHarness benchmarkNamed: 'Queens') equals: AwfyQueens.
	self should: [ AwfyHarness benchmarkNamed: 'queens' ] raise: Error
]

{ #category : #harness }
AwfyTest >> testTheHarnessRunsAndTimes [
	self assert: (AwfyHarness run: 'Sieve 2 1') >= 0
]

{ #category : #collections }
AwfyTest >> testTheSearchTreeForgetsKeys [
	"Take out the numbers from 0 to 99 in a mixed order. What is left stays in order, and nothing else is lost."
	| tree var next |
	tree := CdRedBlackTree new.
	0 to: 99 do: [ :i | tree at: (CdCallSign value: i * 37 \\ 100) put: i ].
	next := 0.
	100 to: 1 by: -1 do: [ :size |
		| var previous var count |
		previous := -1.
		count := 0.
		tree forEach: [ :entry |
			self assert: entry key value > previous.
			previous := entry key value.
			count := count + 1 ].
		self assert: count equals: size.
		self assert: (tree remove: (CdCallSign value: next)) notNil.
		self assert: (tree at: (CdCallSign value: next)) isNil.
		next := next + 61 \\ 100 ].
	self assert: (tree remove: (CdCallSign value: 5)) isNil
]

{ #category : #collections }
AwfyTest >> testVectorsSort [
	| vector |
	vector := SomVector new.
	0 to: 99 do: [ :i | vector append: i * 37 \\ 100 ].
	vector sort: [ :a :b | a <= b ].
	1 to: 100 do: [ :i | self assert: (vector at: i) equals: i - 1 ]
]

{ #category : #collections }
AwfyTest >> testDictionariesGrow [
	| dictionary blocks |
	dictionary := SomIdentityDictionary new.
	blocks := (1 to: 100) collect: [ :i | HavlakBasicBlock new initialize: i * 8 ].
	blocks do: [ :each | dictionary at: each put: each customHash ].
	self assert: dictionary size equals: 100.
	blocks do: [ :each | self assert: (dictionary at: each) equals: each customHash ].
	self assert: (dictionary at: (HavlakBasicBlock new initialize: 8)) isNil
]

{ #category : #json }
AwfyTest >> testJsonTexts [
	| value |
	value := (AwfyJsonParser new initialize: ' { "a" : [ 1 , -2.5e3 , true , null ] , "bcd" : "x\"y" } ') parse.
	self assert: value isObject.
	self assert: value size equals: 2.
	self assert: (value at: 'a') size equals: 4.
	self assert: ((value at: 'a') at: 2) asString equals: '-2.5e3'.
	self assert: ((value at: 'a') at: 3) isTrue.
	self assert: ((value at: 'a') at: 4) isNull.
	self assert: (value at: 'bcd') isString
]

{ #category : #json }
AwfyTest >> testAWrongJsonTextIsRefused [
	| failure |
	failure := (AwfyJsonParser new initialize: '{"a":[1,}') parse.
	self assert: failure message equals: 'Expected value'.
	self assert: failure offset equals: 9
]
