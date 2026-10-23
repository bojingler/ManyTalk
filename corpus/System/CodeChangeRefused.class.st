"I am signalled by PackageManager apply: in the requester's own process when the manager's turn
answered a CodeChangeRefusal instead of applying the change (ADR-021 C.1: a request answers the
change's result or signals its refusal). refusal is that value, tag its tag (#compileFailed,
#stale, #refused, #unavailable or #notFound) and my messageText its text; nothing in the image
changed. A requester that prefers the value — the web tools map it onto their error tags — uses
PackageManager apply:ifRefused: and I am never signalled. An Error with a typed escape schema
carrying the refusal."
Class {
	#name : #CodeChangeRefused,
	#superclass : #Error,
	#instVars : [ 'refusal' ],
	#escapeSchema : { #tag : #CodeChangeRefused, #delivery : #typed, #fields : { #messageText : #immutableText, #refusal : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'System'
}

{ #category : #signalling }
CodeChangeRefused class >> signalFor: aCodeChangeRefusal [
	"Signal the refusal aCodeChangeRefusal describes."
	^ self new setRefusal: aCodeChangeRefusal; signal: aCodeChangeRefusal text
]

{ #category : #initialization }
CodeChangeRefused >> setRefusal: aCodeChangeRefusal [
	refusal := aCodeChangeRefusal
]

{ #category : #accessing }
CodeChangeRefused >> refusal [
	"The CodeChangeRefusal the manager answered."
	^ refusal
]

{ #category : #accessing }
CodeChangeRefused >> tag [
	"The refusal's tag."
	^ refusal isNil ifTrue: [ nil ] ifFalse: [ refusal tag ]
]

{ #category : #accessing }
CodeChangeRefused >> description [
	^ refusal isNil ifTrue: [ 'code change refused' ] ifFalse: [ refusal tag asString, ': ', refusal text ]
]
