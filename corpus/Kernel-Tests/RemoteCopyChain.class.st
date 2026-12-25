"Fixture of RemoteStandInTest (ADR-T01 D.11): a chain of objects whose class copies its next link by a
deep copy of its own, begun inside the one that reached it, and then a stand-in it holds. copies, one
Array for the whole chain, counts how often a link was copied."
Class {
	#name : #RemoteCopyChain,
	#superclass : #IdentityObject,
	#instVars : [ 'next', 'remote', 'copies' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
RemoteCopyChain class >> ofLinks: aCount around: aStandIn [
	| counter var chain |
	counter := Array with: 0.
	chain := nil.
	aCount timesRepeat: [ chain := self basicNew setNext: chain remote: aStandIn copies: counter ].
	^ chain
]

{ #category : #initialization }
RemoteCopyChain >> setNext: aChainOrNil remote: aStandIn copies: anArray [
	next := aChainOrNil.
	remote := aStandIn.
	copies := anArray
]

{ #category : #accessing }
RemoteCopyChain >> copies [
	^ copies
]

{ #category : #accessing }
RemoteCopyChain >> remote [
	^ remote
]

{ #category : #accessing }
RemoteCopyChain >> links [
	^ next isNil ifTrue: [ 1 ] ifFalse: [ next links + 1 ]
]

{ #category : #copying }
RemoteCopyChain >> deepCopyInto: someCopies [
	"What a class should not do, and one may: an effect, and a deep copy of its own."
	| copy |
	copies at: 1 put: (copies at: 1) + 1.
	copy := self shallowCopy.
	someCopies at: self put: copy.
	copy setNext: next deepCopy remote: (someCopies copyOf: remote inSlot: 2 of: copy) copies: copies.
	^ copy
]
