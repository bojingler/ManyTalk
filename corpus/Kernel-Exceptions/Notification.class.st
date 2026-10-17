"I am a resumable exception that means nothing when unhandled: defaultAction answers nil, so an
unhandled Notification signal simply evaluates to nil."
Class {
	#name : #Notification,
	#superclass : #Exception,
	#escapeSchema : { #tag : #Notification, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #'handler control' }
Notification >> defaultAction [
	^ nil
]
