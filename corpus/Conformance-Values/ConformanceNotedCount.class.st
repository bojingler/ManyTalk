"Fixture: a value class whose equality key names an inherited field beside its own and leaves the
other inherited field, unit, out (§1.7.1)."
Class {
	#name : #ConformanceNotedCount,
	#superclass : #ConformanceCount,
	#kind : #value,
	#fields : [ #note ],
	#equalityKey : [ #note, #count ],
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceNotedCount class >> unit: aSymbol count: aNumber note: aString [
	^ self basicNew setUnit: aSymbol; setCount: aNumber; setNote: aString; complete
]

{ #category : #initialization }
ConformanceNotedCount >> setNote: aString [
	note := aString
]

{ #category : #accessing }
ConformanceNotedCount >> note [
	^ note
]
