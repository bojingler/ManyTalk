"I am a resumable exception that reports a condition the user may want to know about but that
does not prevent continuing: unhandled, I print my message on the Transcript and resume with nil."
Class {
	#name : #Warning,
	#superclass : #Exception,
	#escapeSchema : { #tag : #Warning, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #'handler control' }
Warning >> defaultAction [
	Transcript show: 'Warning: '; show: self messageText; cr.
	^ nil
]
