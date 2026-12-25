"Fixture of the restart offers' tests: an Error that can be resumed and whose schema names the kind of the
value it may be resumed with from outside, so that its signal offers #resume (§19.12.2). Unhandled it
ends its process as every Error does. With a holder that not everybody may have, the summary of its offer
has no field, for the schema names no alternative. ConformanceResumableFailure is a resumable exception
whose schema names no kind; its process goes on when nobody handles it."
Class {
	#name : #ConformanceOfferedCondition,
	#superclass : #Error,
	#instVars : [ 'holder' ],
	#escapeSchema : { #tag : #OfferedCondition, #delivery : #typed, #resumption : #scalar, #fields : { #messageText : #immutableText, #holder : #survivingReference } },
	#category : 'Conformance-Schemas'
}

{ #category : #testing }
ConformanceOfferedCondition >> isResumable [
	^ true
]

{ #category : #'instance creation' }
ConformanceOfferedCondition class >> holding: anObject [
	^ self new setHolder: anObject; yourself
]

{ #category : #initialization }
ConformanceOfferedCondition >> setHolder: anObject [
	holder := anObject
]

{ #category : #accessing }
ConformanceOfferedCondition >> holder [
	^ holder
]
