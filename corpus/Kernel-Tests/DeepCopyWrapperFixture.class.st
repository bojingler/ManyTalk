"Fixture of RemoteStandInTest: a wrapper, equal to another by its part, that a deepCopyInto: of its own copies: it
sends its part deepCopyIn: and stores the copy itself, so that the walk is not asked for the slot."
Class {
	#name : #DeepCopyWrapperFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'part' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
DeepCopyWrapperFixture class >> on: anObject [
	^ self new setPart: anObject
]

{ #category : #accessing }
DeepCopyWrapperFixture >> part [
	^ part
]

{ #category : #initialization }
DeepCopyWrapperFixture >> setPart: anObject [
	part := anObject
]

{ #category : #comparing }
DeepCopyWrapperFixture >> = anObject [
	^ (Behavior classOf: anObject) == DeepCopyWrapperFixture and: [ part = anObject part ]
]

{ #category : #comparing }
DeepCopyWrapperFixture >> hash [
	^ part hash
]

{ #category : #copying }
DeepCopyWrapperFixture >> deepCopyInto: copies [
	| copy |
	copy := DeepCopyWrapperFixture new.
	copies at: self put: copy.
	copy setPart: (part deepCopyIn: copies).
	^ copy
]
