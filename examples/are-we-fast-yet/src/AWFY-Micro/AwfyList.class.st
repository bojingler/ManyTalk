"Takeuchi's function over three lists, their lengths compared element by element. Shows: recursion, and walking along
linked objects.
Ported from List.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyList,
	#superclass : #AwfyBenchmark,
	#instVars : [ #takCount ],
	#category : 'AWFY-Micro'
}

{ #category : #describing }
AwfyList class >> benchmarkName [
	^ 'List'
]

{ #category : #describing }
AwfyList class >> measuredSize [
	^ 1500
]

{ #category : #initialization }
AwfyList >> initialize [
	takCount := 0
]

{ #category : #running }
AwfyList >> benchmark [
	| result |
	takCount := 0.
	result := self takX: (self makeList: 15) y: (self makeList: 10) z: (self makeList: 6).
	^ result length + result sum
]

{ #category : #running }
AwfyList >> verifyResult: result [
	^ result = 65 and: [ takCount = 2809 ]
]

{ #category : #private }
AwfyList >> makeList: length [
	^ length = 0
		ifTrue: [ nil ]
		ifFalse: [ AwfyListElement new initialize: length with: (self makeList: length - 1) ]
]

{ #category : #private }
AwfyList >> isShorter: x than: y [
	| var xTail var yTail |
	xTail := x.
	yTail := y.
	[ yTail isNil ] whileFalse: [
		xTail isNil ifTrue: [ ^ true ].
		xTail := xTail next.
		yTail := yTail next ].
	^ false
]

{ #category : #private }
AwfyList >> takX: x y: y z: z [
	takCount := takCount + 1.
	^ (self isShorter: y than: x)
		ifTrue: [
			self
				takX: (self takX: x next y: y z: z)
				y: (self takX: y next y: z z: x)
				z: (self takX: z next y: x z: y) ]
		ifFalse: [ z ]
]
