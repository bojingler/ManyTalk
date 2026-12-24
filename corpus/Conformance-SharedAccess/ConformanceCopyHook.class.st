"Fixture of ConformanceCopyTest (§28.2; F-34.3-617, F-34.3-625): an ordinary identity object whose copy
runs a hook that keeps the new object in the collection both hold and then signals, and whose
initialize a raw instantiation does not run. It serves as an actor's behaviour too."
Class {
	#name : #ConformanceCopyHook,
	#superclass : #IdentityObject,
	#instVars : [ 'payload', 'kept' ],
	#category : 'Conformance-SharedAccess'
}

{ #category : #'instance creation' }
ConformanceCopyHook class >> newActorBehaviour: anObject [
	^ self new
]

{ #category : #initialization }
ConformanceCopyHook >> initialize [
	payload := #initialized.
	kept := OrderedCollection new
]

{ #category : #copying }
ConformanceCopyHook >> postCopy [
	kept add: self.
	^ self error: 'the hook of a copy'
]

{ #category : #accessing }
ConformanceCopyHook >> payload [
	^ payload
]

{ #category : #accessing }
ConformanceCopyHook >> payload: anObject [
	payload := anObject
]

{ #category : #accessing }
ConformanceCopyHook >> kept [
	^ kept
]
