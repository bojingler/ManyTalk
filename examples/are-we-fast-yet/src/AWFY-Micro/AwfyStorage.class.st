"A tree of Arrays, seven levels deep. Shows: making many small objects, and collecting them.
Ported from Storage.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyStorage,
	#superclass : #AwfyBenchmark,
	#instVars : [ #count, #leafSum ],
	#category : 'AWFY-Micro'
}

{ #category : #describing }
AwfyStorage class >> benchmarkName [
	^ 'Storage'
]

{ #category : #describing }
AwfyStorage class >> measuredSize [
	^ 1000
]

{ #category : #initialization }
AwfyStorage >> initialize [
	count := 0.
	leafSum := 0
]

{ #category : #running }
AwfyStorage >> benchmark [
	| random |
	random := SomRandom new.
	count := 0.
	leafSum := 0.
	self buildTreeDepth: 7 with: random.
	^ leafSum
]

{ #category : #running }
AwfyStorage >> verifyResult: result [
	^ result = 22420 and: [ count = 5461 ]
]

{ #category : #private }
AwfyStorage >> buildTreeDepth: depth with: random [
	count := count + 1.
	^ depth = 1
		ifTrue: [
			| leaf |
			leaf := Array new: random next \\ 10 + 1.
			leafSum := leafSum + leaf size.
			leaf ]
		ifFalse: [
			| children |
			children := Array new: 4.
			1 to: 4 do: [ :i | children at: i put: (self buildTreeDepth: depth - 1 with: random) ].
			children ]
]
