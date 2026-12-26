"Fixture: a value class with a field of its own below one without (ConformanceBareQuantity) and an
abstract one with a field (ConformanceQuantity). It names no equality key, so unit and count are
its key, the inherited field first (§1.7.1); count is constrained, here and in ConformanceNotedCount
(§1.9.2)."
Class {
	#name : #ConformanceCount,
	#superclass : #ConformanceBareQuantity,
	#kind : #value,
	#fields : [ #count ],
	#constraints : { #count : #number },
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceCount class >> unit: aSymbol count: aNumber [
	^ self basicNew setUnit: aSymbol; setCount: aNumber; complete
]

{ #category : #initialization }
ConformanceCount >> setCount: aNumber [
	count := aNumber
]

{ #category : #accessing }
ConformanceCount >> count [
	^ count
]
