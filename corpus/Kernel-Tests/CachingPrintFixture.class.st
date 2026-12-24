"An object that keeps what its first printOn: made in a slot of its own, as a program's classes do,
for SelectedRegionTest and ToolSessionTest (slice WS-RG): printed under a selected region that admits
allocations, what it keeps must be the region's as it is itself, or a unit over the region cannot be
sent. It answers handles:, so that it can stand for the exception should:raise: prints."
Class {
	#name : #CachingPrintFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'kept' ],
	#category : 'Kernel-Tests'
}

{ #category : #printing }
CachingPrintFixture >> printOn: aStream [
	kept isNil ifTrue: [ kept := Array with: #kept with: nil ].
	aStream nextPutAll: 'a caching object'
]

{ #category : #accessing }
CachingPrintFixture >> at: anInteger [
	"What ActorTestRecorder reads of a root it receives; nil at: is refused before I was printed."
	^ kept at: anInteger
]

{ #category : #accessing }
CachingPrintFixture >> at: anInteger put: anObject [
	^ kept at: anInteger put: anObject
]

{ #category : #testing }
CachingPrintFixture >> handles: anException [
	^ true
]
