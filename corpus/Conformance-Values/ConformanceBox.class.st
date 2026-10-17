"Fixture: a value embedding an identity object (contents). The embedded reference contributes
the referent's identity to equality and hashing, never its mutable contents (§1.4, §1.7.3)."
Class {
	#name : #ConformanceBox,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #contents ],
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceBox class >> around: anObject [
	^ self basicNew setContents: anObject; complete
]

{ #category : #initialization }
ConformanceBox >> setContents: anObject [
	contents := anObject
]

{ #category : #accessing }
ConformanceBox >> contents [
	^ contents
]
