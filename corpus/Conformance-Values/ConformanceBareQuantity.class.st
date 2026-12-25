"Fixture: a value class that declares no field and inherits one from an abstract class
(ConformanceQuantity). It names no equality key, so the inherited field is its key (§1.7.1)."
Class {
	#name : #ConformanceBareQuantity,
	#superclass : #ConformanceQuantity,
	#kind : #value,
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceBareQuantity class >> unit: aSymbol [
	^ self basicNew setUnit: aSymbol; complete
]
