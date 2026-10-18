"Fixture of ExportProjectionTest (ADR-016 §3): an identity object whose projection declares
#nodes 6. Every description and every encoded field or element value is a node, so a collection
of ten elements in its one field is cut after its third element and marked #truncated #nodes."
Class {
	#name : #ProjectionNodeBudgetFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'items' ],
	#exportProjection : { #fields : { #items : #projection }, #limits : { #nodes : 6 } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionNodeBudgetFixture class >> items: aCollection [
	^ self new setItems: aCollection
]

{ #category : #initialization }
ProjectionNodeBudgetFixture >> setItems: aCollection [
	items := aCollection
]
