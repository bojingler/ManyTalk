"Fixture of the restart offers' tests: an Error that can be resumed and whose schema names the kind of the
value it may be resumed with from outside, so that its signal offers #resume (§19.12.2). Unhandled it
ends its process as every Error does. ConformanceResumableFailure is a resumable exception whose schema
names no kind; its process goes on when nobody handles it."
Class {
	#name : #ConformanceOfferedCondition,
	#superclass : #Error,
	#escapeSchema : { #tag : #OfferedCondition, #delivery : #typed, #resumption : #scalar, #fields : { #messageText : #immutableText } },
	#category : 'Conformance-Schemas'
}

{ #category : #testing }
ConformanceOfferedCondition >> isResumable [
	^ true
]
