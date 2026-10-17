"I am the producer side of a Generator (ADR-011 H.7), the one argument of the generator block,
created in the producer task over the queue's SharedReference. yield: appends an element to the
SharedQueue: a value, a shared reference or a protocol object crosses to the consumer; a
process-owned object fails with BoundaryViolation before the queue changes (F-34.3-017), which
ends the producer and reaches the consumer as the producer's safe failure. yield: waits while the
consumer lags by the queue's capacity (a cancellation point, so close reaches a waiting
producer). value: is yield:, so a yielder can stand where a one-argument block is expected
(aCollection do: yielder). I am owned by the producer process."
Class {
	#name : #GeneratorYielder,
	#superclass : #IdentityObject,
	#instVars : [ 'queue' ],
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
GeneratorYielder class >> on: aSharedReference [
	"A yielder over the queue storage aSharedReference, in the producer's process."
	^ self new setQueue: (SharedQueue on: aSharedReference)
]

{ #category : #initialization }
GeneratorYielder >> setQueue: aSharedQueue [
	queue := aSharedQueue
]

{ #category : #yielding }
GeneratorYielder >> yield: anObject [
	"Hand anObject to the consumer and answer it; waits while the queue is full. anObject must
	be admissible for repeated sharing (BoundaryViolation otherwise)."
	^ queue nextPut: anObject
]

{ #category : #yielding }
GeneratorYielder >> yieldAll: anIterable [
	"Yield each element of anIterable in turn (an ordinary local enumeration in the producer)."
	anIterable do: [ :each | self yield: each ].
	^ anIterable
]

{ #category : #evaluating }
GeneratorYielder >> value: anObject [
	^ self yield: anObject
]

{ #category : #printing }
GeneratorYielder >> printOn: aStream [
	aStream nextPutAll: 'a GeneratorYielder'
]
