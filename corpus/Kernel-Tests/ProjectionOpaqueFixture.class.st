"Fixture of ExportProjectionTest (ADR-016 §3): an identity object whose class chain declares no
export projection. A projected field holding one is described by its class name only, marked
#noProjection; its contents are never read."
Class {
	#name : #ProjectionOpaqueFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'contents' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionOpaqueFixture class >> holding: anObject [
	^ self new setContents: anObject
]

{ #category : #initialization }
ProjectionOpaqueFixture >> setContents: anObject [
	contents := anObject
]
