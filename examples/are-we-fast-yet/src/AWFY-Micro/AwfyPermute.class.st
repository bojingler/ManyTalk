"Every order of seven elements of an Array. Shows: recursion with changes of an Array between the calls.
Ported from Permute.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyPermute,
	#superclass : #AwfyBenchmark,
	#instVars : [ #count, #checksum, #v ],
	#category : 'AWFY-Micro'
}

{ #category : #describing }
AwfyPermute class >> benchmarkName [
	^ 'Permute'
]

{ #category : #describing }
AwfyPermute class >> measuredSize [
	^ 1000
]

{ #category : #initialization }
AwfyPermute >> initialize [
	count := 0.
	checksum := 0
]

{ #category : #running }
AwfyPermute >> benchmark [
	count := 0.
	checksum := 0.
	v := Array new: 7.
	v at: 1 put: 0.
	v at: 2 put: 1.
	v at: 3 put: 2.
	v at: 4 put: 3.
	v at: 5 put: 4.
	v at: 6 put: 5.
	v at: 7 put: 6.
	self permute: 7.
	^ checksum
]

{ #category : #running }
AwfyPermute >> verifyResult: result [
	^ result = 720 and: [ count = 8660 ]
]

{ #category : #private }
AwfyPermute >> permute: n [
	count := count + 1.
	n ~= 1
		ifTrue: [
			self permute: n - 1.
			n - 1 to: 1 by: -1 do: [ :i |
				self swap: n with: i.
				self permute: n - 1.
				self swap: n with: i ] ]
		ifFalse: [ checksum := checksum * 31 + (v at: 1) bitAnd: 65535 ]
]

{ #category : #private }
AwfyPermute >> swap: i with: j [
	| temporary |
	temporary := v at: i.
	v at: i put: (v at: j).
	v at: j put: temporary
]
