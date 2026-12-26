"Fixture of RemoteStandInTest: a Dictionary of a class with a rule of its own for its keys, pairs, which it
sends a message when one is stored. A deep copy stores the copies of its keys with at:put: too, and no
other object in their stead unless a key holds a remote object (RemoteDeepCopies)."
Class {
	#name : #DeepCopyCheckedDictionary,
	#superclass : #Dictionary,
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
DeepCopyCheckedDictionary >> at: aKey put: anObject [
	aKey size = 2 ifFalse: [ ^ self error: 'a key is a pair' ].
	^ super at: aKey put: anObject
]
