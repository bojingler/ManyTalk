"A fixture of SentenceTest's subclasses: an error with an export schema."
Class {
	#name : #SentenceTypedError,
	#superclass : #Error,
	#instVars : [ 'code', 'ref', 'hidden' ],
	#escapeSchema : { #tag : #SentenceTypedError, #delivery : #typed, #fields : { #messageText : #immutableText, #code : #completedValue, #ref : #survivingReference }, #omitting : { #signalContext : nil, #hidden : nil } },
	#category : 'Conformance-Sentences'
}

{ #category : #accessing }
SentenceTypedError >> code [
	^ code
]

{ #category : #accessing }
SentenceTypedError >> code: x [
	code := x
]

{ #category : #accessing }
SentenceTypedError >> ref [
	^ ref
]

{ #category : #accessing }
SentenceTypedError >> hidden [
	^ hidden
]

{ #category : #accessing }
SentenceTypedError >> hidden: x [
	hidden := x
]
