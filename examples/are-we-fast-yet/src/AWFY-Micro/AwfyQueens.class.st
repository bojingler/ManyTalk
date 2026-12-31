"Eight queens on a chess board, none attacking another, found ten times by trying. Shows: loops with Arrays of
Booleans, recursion, and leaving a loop early.
Ported from Queens.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyQueens,
	#superclass : #AwfyBenchmark,
	#instVars : [ #freeMaxs, #freeRows, #freeMins, #queenRows, #count, #checksum ],
	#category : 'AWFY-Micro'
}

{ #category : #describing }
AwfyQueens class >> benchmarkName [
	^ 'Queens'
]

{ #category : #describing }
AwfyQueens class >> measuredSize [
	^ 1000
]

{ #category : #initialization }
AwfyQueens >> initialize [
	count := 0.
	checksum := 0
]

{ #category : #running }
AwfyQueens >> benchmark [
	| var result |
	count := 0.
	checksum := 0.
	result := true.
	1 to: 10 do: [ :i | result := result and: [ self queens ] ].
	^ result
]

{ #category : #running }
AwfyQueens >> verifyResult: result [
	^ result and: [ count = 1130 and: [ checksum = 20884 ] ]
]

{ #category : #private }
AwfyQueens >> queens [
	| result |
	freeRows := Array new: 8 withAll: true.
	freeMaxs := Array new: 16 withAll: true.
	freeMins := Array new: 16 withAll: true.
	queenRows := Array new: 8 withAll: -1.
	result := self placeQueen: 1.
	checksum := checksum * 31 + ((queenRows at: 1) - 1) * 31 + ((queenRows at: 8) - 1) bitAnd: 65535.
	^ result
]

{ #category : #private }
AwfyQueens >> placeQueen: c [
	count := count + 1.
	1 to: 8 do: [ :r |
		(self row: r column: c) ifTrue: [
			queenRows at: r put: c.
			self row: r column: c put: false.
			c = 8 ifTrue: [ ^ true ].
			(self placeQueen: c + 1) ifTrue: [ ^ true ].
			self row: r column: c put: true ] ].
	^ false
]

{ #category : #private }
AwfyQueens >> row: r column: c [
	^ (freeRows at: r) and: [ (freeMaxs at: c + r) and: [ freeMins at: c - r + 8 ] ]
]

{ #category : #private }
AwfyQueens >> row: r column: c put: aBoolean [
	freeRows at: r put: aBoolean.
	freeMaxs at: c + r put: aBoolean.
	freeMins at: c - r + 8 put: aBoolean
]
