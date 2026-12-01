"I am a piece of JSON already rendered, which TesseraHistoryWriter puts into a document as it stands instead of quoting it as a string."
Class {
	#name : #TesseraJsonText,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #text ],
	#equalityKey : [ #text ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraJsonText class >> text: aString [
	^ self basicNew setText: aString; complete
]

{ #category : #initialization }
TesseraJsonText >> setText: aString [
	text := aString
]

{ #category : #accessing }
TesseraJsonText >> text [
	^ text
]
