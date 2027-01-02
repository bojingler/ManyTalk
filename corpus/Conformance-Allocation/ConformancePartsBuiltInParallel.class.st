"Fixture of ConformanceDirectAllocationTest: an object whose initialize makes its parts in the callbacks of a parallel collection, and others with collect:
(F-34.3-544)."
Class {
	#name : #ConformancePartsBuiltInParallel,
	#superclass : #IdentityObject,
	#instVars : [ 'parts', 'others' ],
	#category : 'Conformance-Allocation'
}

{ #category : #initialization }
ConformancePartsBuiltInParallel >> initialize [
	parts := #(1 2 3) parallelCollect: [ :i | Array with: i ].
	others := #(1 2 3) collect: [ :i | Array with: i ]
]

{ #category : #accessing }
ConformancePartsBuiltInParallel >> parts [
	^ parts
]

{ #category : #accessing }
ConformancePartsBuiltInParallel >> others [
	^ others
]
