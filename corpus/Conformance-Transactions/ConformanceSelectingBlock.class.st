"Fixture of the re-signal's tests (§18.1): what stands in the place of an exception class in on:do:, and
decides by a block whether the handler takes an exception. The block may do anything, a signal included."
Class {
	#name : #ConformanceSelectingBlock,
	#superclass : #IdentityObject,
	#instVars : [ 'block' ],
	#category : 'Conformance-Transactions'
}

{ #category : #'instance creation' }
ConformanceSelectingBlock class >> selecting: aBlock [
	^ self new setBlock: aBlock; yourself
]

{ #category : #initialization }
ConformanceSelectingBlock >> setBlock: aBlock [
	block := aBlock
]

{ #category : #'handler selection' }
ConformanceSelectingBlock >> handles: anException [
	^ block value: anException
]
