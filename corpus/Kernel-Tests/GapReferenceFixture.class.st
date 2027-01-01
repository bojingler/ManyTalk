"Fixture of SharedQueueTest: stands for the reference of a queue's storage in one facade (setReference:), and
passes the checkpoint gap before each store, so that a schedule can hold a process between the counter that
it has read and what it stores then."
Class {
	#name : #GapReferenceFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'reference', 'gap' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
GapReferenceFixture class >> on: aSharedReference gap: aSymbol [
	^ self new setReference: aSharedReference gap: aSymbol; yourself
]

{ #category : #accessing }
GapReferenceFixture >> at: index [
	^ reference at: index
]

{ #category : #accessing }
GapReferenceFixture >> at: index put: anObject [
	Checkpoint reach: gap.
	^ reference at: index put: anObject
]

{ #category : #accessing }
GapReferenceFixture >> size [
	^ reference size
]

{ #category : #initialization }
GapReferenceFixture >> setReference: aSharedReference gap: aSymbol [
	reference := aSharedReference.
	gap := aSymbol
]
