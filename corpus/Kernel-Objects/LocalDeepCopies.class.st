"I am the map and the walk with which every deep copy begins (IdentityObject >> deepCopy, RemoteObject
>> deepCopy; branch TESSERA, ADR-T01 D.11): DeepCopies' own, which asks nothing about stand-ins of
remote objects, so that a program without them pays nothing for them. Where the walk meets one, the
stand-in finds me as the map it is copied into (RemoteStandIn >> deepCopyIn:) and tells me
(meetStandIn). The walk is abandoned then, as one outside a transaction is at an object another
execution may write — its copies are garbage, nothing else was written — and the whole deep copy is
walked again from the receiver by RemoteDeepCopies, which defers the stand-ins it meets. A walk
reaches a member of a hashed collection by deepCopyIn: before anything hashes it, so that no message
goes to a stand-in's home on the way.

While allocateDuring: selects a shared region I may not hold the block that abandons a walk; there a
deep copy is RemoteDeepCopies' from the start."
Class {
	#name : #LocalDeepCopies,
	#superclass : #DeepCopies,
	#instVars : [ 'leave', 'metStandIn' ],
	#category : 'Kernel-Objects'
}

{ #category : #copying }
LocalDeepCopies class >> deepCopyOf: anObject [
	"anObject's deep copy (DeepCopies class >> deepCopyOf:), mine where the walk meets no stand-in,
	else RemoteDeepCopies'."
	| walked |
	walked := self walkOf: anObject.
	walked isNil ifTrue: [ ^ RemoteDeepCopies deepCopyOf: anObject ].
	walked afterWalk.
	^ walked result
]

{ #category : #copying }
LocalDeepCopies class >> walkOf: anObject [
	"The map of a complete walk of anObject, outside any transaction or inside one, as DeepCopies
	class >> deepCopyOf: decides; nil where it met a stand-in, or may not hold a block."
	| var walked |
	walked := self new.
	walked basicIsShared ifTrue: [ ^ nil ].
	Transaction isActive ifFalse: [
		(walked walkOutside: anObject) ifTrue: [ ^ walked ].
		walked metStandIn ifTrue: [ ^ nil ] ].
	walked := Transaction atomic: [ self new walkInside: anObject ].
	^ walked metStandIn ifTrue: [ nil ] ifFalse: [ walked ]
]

{ #category : #walking }
LocalDeepCopies >> walkInside: anObject [
	"Walk anObject inside the transaction that runs; answer me, the walk complete or abandoned at a
	stand-in (metStandIn)."
	leave := [ ^ self ].
	self walk: anObject.
	leave := nil
]

{ #category : #walking }
LocalDeepCopies >> meetStandIn [
	"The walk has met a stand-in: abandon it, wherever it runs."
	metStandIn := true.
	escape ifNotNil: [ ^ escape value ].
	^ leave value
]

{ #category : #testing }
LocalDeepCopies >> metStandIn [
	"Whether my walk was abandoned at a stand-in."
	^ metStandIn == true
]

{ #category : #testing }
LocalDeepCopies >> isWalking [
	"Whether my walk runs, and may be abandoned."
	^ escape notNil or: [ leave notNil ]
]
