"I am the lazy stream that collect: on a stream answers (ADR-010 Decision 4): each element I
supply is the result of evaluating my block with the next element of my source stream, pulled
from the source only when I am read (next, do:, upToEnd), so no intermediate collection is ever
allocated and a pipeline of collect: and select: over a stream runs in constant space. I am
read-only and owned by the enumerating process like any stream; my tier is the stream tier of
the contract (not repeatable), and reading me consumes my source. peek evaluates the block on
the source's peek, so a block with effects runs once more than the elements read; upToEnd and
next: answer Arrays, because the block may change the kind of the elements."
Class {
	#name : #CollectStream,
	#superclass : #Stream,
	#instVars : [ 'source', 'block' ],
	#category : 'Kernel-Text'
}

{ #category : #'instance creation' }
CollectStream class >> on: aStream collect: aBlock [
	^ (self newHolding: aBlock) setSource: aStream block: aBlock
]

{ #category : #initialization }
CollectStream >> setSource: aStream block: aBlock [
	source := aStream.
	block := aBlock
]

{ #category : #testing }
CollectStream >> atEnd [
	^ source atEnd
]

{ #category : #reading }
CollectStream >> next [
	"The block's result for the source's next element, which is consumed; nil at the end."
	self atEnd ifTrue: [ ^ nil ].
	^ block value: source next
]

{ #category : #reading }
CollectStream >> peek [
	"The block's result for the source's next element, which stays unread, so the block is
	evaluated again when next reads it; nil at the end."
	self atEnd ifTrue: [ ^ nil ].
	^ block value: source peek
]
