"I stand for a stand-in of a remote object in a collection a deep copy rebuilds, until the walk is
complete (RemoteDeepCopies, branch TESSERA; ADR-T01 D.11): a member of a Set, IdentitySet,
WeakIdentitySet or Bag, or a key of a dictionary. I am equal to nothing but myself and hash as
myself (Object >> =, Object >> hash for an identity object), so that the rebuild sends the stand-in
neither hash nor =, which it would forward to its home; afterWalk puts the stand-in's copy in my
place. I stand as well for the copy of a member or a key that holds a stand-in, and may hash by it
(holding:), until that has its copy. I know the stand-in I stand for, or the copy, so that an entry
recorded under me finds the key's copy (copyIn:). One deep copy makes me and drops me; I am never part of its result."
Class {
	#name : #RemoteCopyPlaceholder,
	#superclass : #IdentityObject,
	#instVars : [ 'standIn', 'held' ],
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
RemoteCopyPlaceholder class >> for: aStandIn [
	"A placeholder of aStandIn's for one deep copy."
	^ self basicNew setStandIn: aStandIn
]

{ #category : #'instance creation' }
RemoteCopyPlaceholder class >> holding: aCopy [
	"A placeholder of aCopy, the copy of a member or a key that waits for its place."
	^ self basicNew setHeld: aCopy
]

{ #category : #accessing }
RemoteCopyPlaceholder >> copyIn: copies [
	"What takes my place: the copy I hold, or my stand-in's in copies, a RemoteDeepCopies."
	^ nil == held ifTrue: [ standIn deepCopyIn: copies ] ifFalse: [ held ]
]

{ #category : #accessing }
RemoteCopyPlaceholder >> standIn [
	"The stand-in I stand for; nil where I hold a copy."
	^ standIn
]

{ #category : #initialization }
RemoteCopyPlaceholder >> setStandIn: aStandIn [
	standIn := aStandIn
]

{ #category : #initialization }
RemoteCopyPlaceholder >> setHeld: aCopy [
	held := aCopy
]
