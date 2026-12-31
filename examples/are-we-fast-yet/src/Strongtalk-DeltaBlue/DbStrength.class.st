"How important a constraint is, a value: from #required to #weakDefault, a stronger one with a smaller number.
Strengths, one for each process, finds a strength by its symbol.
Ported from Strength.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #DbStrength,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #symbolicValue, #arithmeticValue ],
	#classVars : [ 'AbsoluteStrongest', 'AbsoluteWeakest', 'Required', 'local Strengths := [ DbStrength newStrengths ]' ],
	#category : 'Strongtalk-DeltaBlue'
}

{ #category : #'class initialization' }
DbStrength class >> initialize [
	AbsoluteStrongest := self symbol: #absoluteStrongest value: -1000.
	AbsoluteWeakest := self symbol: #absoluteWeakest value: 1000.
	Required := self symbol: #required value: 0
]

{ #category : #'class initialization' }
DbStrength class >> newStrengths [
	| strengths |
	strengths := SomIdentityDictionary new.
	strengths at: #absoluteStrongest put: AbsoluteStrongest.
	strengths at: #required put: Required.
	strengths at: #strongPreferred put: (self symbol: #strongPreferred value: 1).
	strengths at: #preferred put: (self symbol: #preferred value: 2).
	strengths at: #strongDefault put: (self symbol: #strongDefault value: 3).
	strengths at: #default put: (self symbol: #default value: 4).
	strengths at: #weakDefault put: (self symbol: #weakDefault value: 5).
	strengths at: #absoluteWeakest put: AbsoluteWeakest.
	^ strengths
]

{ #category : #'instance creation' }
DbStrength class >> symbol: aSymbol value: aNumber [
	^ self basicNew initialize: aSymbol value: aNumber; complete
]

{ #category : #accessing }
DbStrength class >> of: aSymbol [
	"Answer the strength of that name."
	^ Strengths at: aSymbol
]

{ #category : #accessing }
DbStrength class >> absoluteStrongest [
	^ AbsoluteStrongest
]

{ #category : #accessing }
DbStrength class >> absoluteWeakest [
	^ AbsoluteWeakest
]

{ #category : #accessing }
DbStrength class >> required [
	^ Required
]

{ #category : #initialization }
DbStrength >> initialize: aSymbol value: aNumber [
	symbolicValue := aSymbol.
	arithmeticValue := aNumber
]

{ #category : #accessing }
DbStrength >> arithmeticValue [
	^ arithmeticValue
]

{ #category : #comparing }
DbStrength >> sameAs: aStrength [
	^ arithmeticValue = aStrength arithmeticValue
]

{ #category : #comparing }
DbStrength >> stronger: aStrength [
	^ arithmeticValue < aStrength arithmeticValue
]

{ #category : #comparing }
DbStrength >> weaker: aStrength [
	^ arithmeticValue > aStrength arithmeticValue
]

{ #category : #comparing }
DbStrength >> weakest: aStrength [
	"Answer the weaker of the two."
	^ (aStrength weaker: self) ifTrue: [ aStrength ] ifFalse: [ self ]
]

{ #category : #printing }
DbStrength >> printOn: aStream [
	aStream nextPutAll: '%'; nextPutAll: symbolicValue; nextPutAll: '%'
]
