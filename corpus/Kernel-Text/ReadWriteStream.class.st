"I combine reading and writing over one growable sequence: what has been written up to the read
limit can be read back after reset. Writing past the end grows the sequence as WriteStream does."
Class {
	#name : #ReadWriteStream,
	#superclass : #WriteStream,
	#category : 'Kernel-Text'
}

{ #category : #reading }
ReadWriteStream >> next [
	self atEnd ifTrue: [ ^ nil ].
	position := position + 1.
	^ collection at: position
]

{ #category : #reading }
ReadWriteStream >> peek [
	self atEnd ifTrue: [ ^ nil ].
	^ collection at: position + 1
]

{ #category : #reading }
ReadWriteStream >> upToEnd [
	| start |
	start := position + 1.
	position := readLimit.
	^ collection copyFrom: start to: readLimit
]

{ #category : #enumerating }
ReadWriteStream >> do: aBlock [
	[ self atEnd ] whileFalse: [ aBlock value: self next ]
]
