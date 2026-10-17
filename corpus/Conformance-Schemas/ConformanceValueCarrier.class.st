"Fixture (F-34.3-179): a typed failure carrying a value (ConformanceNoteValue) as a
#completedValue payload."
Class {
	#name : #ConformanceValueCarrier,
	#superclass : #Error,
	#instVars : [ 'note' ],
	#escapeSchema : { #tag : #ConformanceValueCarrier, #delivery : #typed, #fields : { #messageText : #immutableText, #note : #completedValue } },
	#category : 'Conformance-Schemas'
}

{ #category : #initialization }
ConformanceValueCarrier >> setNote: aNoteValue [
	note := aNoteValue
]

{ #category : #accessing }
ConformanceValueCarrier >> note [
	^ note
]
