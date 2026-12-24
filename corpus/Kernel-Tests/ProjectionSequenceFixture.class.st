"Fixture of ExportProjectionTest (ADR-016 §3): an identity object whose projection declares its one
field a #boundedSequence (§19.11.4)."
Class {
	#name : #ProjectionSequenceFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'items' ],
	#exportProjection : { #fields : { #items : #boundedSequence } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionSequenceFixture class >> items: aSequence [
	^ self new setItems: aSequence
]

{ #category : #initialization }
ProjectionSequenceFixture >> setItems: aSequence [
	items := aSequence
]
