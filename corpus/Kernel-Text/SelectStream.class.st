"I am the lazy stream that select: on a stream answers, and reject: too, with the negated block
(ADR-010 Decision 4): I supply the elements of my source stream for which my block answers true,
pulling from the source only when I am read, so no intermediate collection is ever allocated.
Finding the next matching element may consume several source elements; I hold at most one of
them in a lookahead buffer, which is why atEnd and peek read ahead from the source to decide. I
am read-only and owned by the enumerating process like any stream; my tier is the stream tier of
the contract (not repeatable), and reading me consumes my source. upToEnd, upTo: and next:
answer sequences of the source's contentsSpecies, since my elements are the source's: selecting
from a stream over a String yields Strings."
Class {
	#name : #SelectStream,
	#superclass : #Stream,
	#instVars : [ 'source', 'block', 'buffer', 'buffered' ],
	#category : 'Kernel-Text'
}

{ #category : #'instance creation' }
SelectStream class >> on: aStream select: aBlock [
	^ (self newHolding: aBlock) setSource: aStream block: aBlock
]

{ #category : #initialization }
SelectStream >> setSource: aStream block: aBlock [
	source := aStream.
	block := aBlock.
	buffered := false
]

{ #category : #private }
SelectStream >> fillBuffer [
	"Read source elements until one satisfies the block (it is then buffered) or the source
	ends. Mutates my buffer and the source's position."
	[ buffered or: [ source atEnd ] ] whileFalse: [
		| candidate |
		candidate := source next.
		(block value: candidate) ifTrue: [
			buffer := candidate.
			buffered := true ] ]
]

{ #category : #testing }
SelectStream >> atEnd [
	"Whether no matching element remains; reads ahead from the source to find out."
	self fillBuffer.
	^ buffered not
]

{ #category : #reading }
SelectStream >> next [
	"The next element satisfying the block, or nil at the end. Consumes source elements up to
	and including it."
	| element |
	self atEnd ifTrue: [ ^ nil ].
	element := buffer.
	buffer := nil.
	buffered := false.
	^ element
]

{ #category : #reading }
SelectStream >> peek [
	"The next element satisfying the block without consuming it (the source is read ahead to
	it), or nil at the end."
	self atEnd ifTrue: [ ^ nil ].
	^ buffer
]

{ #category : #accessing }
SelectStream >> contentsSpecies [
	^ source contentsSpecies
]
