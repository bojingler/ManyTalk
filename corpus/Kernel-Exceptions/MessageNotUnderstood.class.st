"I am signalled by Object>>doesNotUnderstand: when message lookup fails. I carry the Message and the receiver; both are working objects and are omitted from my escape schema. I am resumable: the value a handler resumes with becomes the value of the failed send."
Class {
	#name : #MessageNotUnderstood,
	#superclass : #Error,
	#instVars : [ 'message', 'receiver' ],
	#escapeSchema : { #tag : #MessageNotUnderstood, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil, #message : nil, #receiver : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #accessing }
MessageNotUnderstood >> message [
	^ message
]

{ #category : #accessing }
MessageNotUnderstood >> message: aMessage [
	message := aMessage
]

{ #category : #accessing }
MessageNotUnderstood >> receiver [
	^ receiver
]

{ #category : #accessing }
MessageNotUnderstood >> receiver: anObject [
	receiver := anObject
]

{ #category : #accessing }
MessageNotUnderstood >> description [
	^ 'Message not understood: ', message selector
]

{ #category : #testing }
MessageNotUnderstood >> isResumable [
	^ true
]
