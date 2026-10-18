"Fixture of ExportProjectionTest (ADR-016 §3): a parse-report-like identity graph — the source
text, a collection of errors and a tree of ProjectionNodeFixtures with back-references to their
parents — that declares an export projection. The scratch field is not named by the projection,
so the encoder never reads it: whatever it holds (a block, a context) never crosses and leaves no
hidden reference."
Class {
	#name : #ProjectionReportFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'source', 'errors', 'tree', 'scratch' ],
	#exportProjection : { #fields : { #source : #immutableText, #errors : #projection, #tree : #projection }, #limits : { #depth : 32, #nodes : 20000, #bytes : 1048576 } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionReportFixture class >> source: aString errors: aCollection tree: aNode [
	^ self new setSource: aString errors: aCollection tree: aNode
]

{ #category : #initialization }
ProjectionReportFixture >> setSource: aString errors: aCollection tree: aNode [
	source := aString.
	errors := aCollection.
	tree := aNode
]

{ #category : #accessing }
ProjectionReportFixture >> scratch: anObject [
	scratch := anObject
]

{ #category : #accessing }
ProjectionReportFixture >> source [
	^ source
]

{ #category : #accessing }
ProjectionReportFixture >> errors [
	^ errors
]

{ #category : #accessing }
ProjectionReportFixture >> tree [
	^ tree
]
