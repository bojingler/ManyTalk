"Fixture of ConformanceRestartDeclarationTest: an object that answers every question as a Symbol or a String
does, and is neither."
Class {
	#name : #ConformancePretendedText,
	#superclass : #IdentityObject,
	#category : 'Conformance-Execution'
}

{ #category : #testing }
ConformancePretendedText >> isSymbol [
	^ true
]

{ #category : #testing }
ConformancePretendedText >> isString [
	^ true
]

{ #category : #testing }
ConformancePretendedText >> isCompleted [
	^ true
]
