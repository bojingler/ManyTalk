"I stand for a stand-in of a remote object in a collection a deep copy rebuilds, until the walk is
complete (RemoteDeepCopies, branch TESSERA; ADR-T01 D.11): a member of a Set, IdentitySet,
WeakIdentitySet or Bag, or a key of a dictionary. I am equal to nothing but myself and hash as
myself (Object >> =, Object >> hash for an identity object), so that the rebuild sends the stand-in
neither hash nor =, which it would forward to its home; afterWalk puts the stand-in's copy in my
place. I know the stand-in I stand for (standIn), so that an entry recorded under me finds the
key's copy. One deep copy makes me and drops me; I am never part of its result."
Class {
	#name : #RemoteCopyPlaceholder,
	#superclass : #IdentityObject,
	#instVars : [ 'standIn' ],
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
RemoteCopyPlaceholder class >> for: aStandIn [
	"A placeholder of aStandIn's for one deep copy."
	^ self basicNew setStandIn: aStandIn
]

{ #category : #accessing }
RemoteCopyPlaceholder >> standIn [
	"The stand-in I stand for."
	^ standIn
]

{ #category : #initialization }
RemoteCopyPlaceholder >> setStandIn: aStandIn [
	standIn := aStandIn
]
