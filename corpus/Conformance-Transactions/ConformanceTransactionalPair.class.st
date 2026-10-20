"Fixture (F-34.3-010, F-34.3-196, F-34.3-229): an identity object with two named fields, left
and right — owner-only storage of the process that creates it, which an attempt writes through
its accessors and through instVarAt:put: and whose entry values a rollback restores (§16.2;
ADR-019 C.2, C.5)."
Class {
	#name : #ConformanceTransactionalPair,
	#superclass : #IdentityObject,
	#instVars : [ 'left', 'right' ],
	#category : 'Conformance-Transactions'
}

{ #category : #'instance creation' }
ConformanceTransactionalPair class >> left: leftObject right: rightObject [
	^ self new setLeft: leftObject right: rightObject
]

{ #category : #initialization }
ConformanceTransactionalPair >> setLeft: leftObject right: rightObject [
	left := leftObject.
	right := rightObject
]

{ #category : #accessing }
ConformanceTransactionalPair >> left [
	^ left
]

{ #category : #accessing }
ConformanceTransactionalPair >> left: anObject [
	left := anObject
]

{ #category : #accessing }
ConformanceTransactionalPair >> right [
	^ right
]

{ #category : #accessing }
ConformanceTransactionalPair >> right: anObject [
	right := anObject
]
