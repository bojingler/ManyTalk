"Fixture of ProjectionAtFurtherBoundariesTest (ADR-016 §3): an identity object whose projection keeps one reference as
itself, where the recipient may have it, and describes the other."
Class {
	#name : #ProjectionKeepingFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'kept', 'made' ],
	#exportProjection : { #fields : { #kept : #survivingReference, #made : #projection } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionKeepingFixture class >> kept: anObject made: another [
	^ self new setKept: anObject made: another
]

{ #category : #initialization }
ProjectionKeepingFixture >> setKept: anObject made: another [
	kept := anObject.
	made := another
]
