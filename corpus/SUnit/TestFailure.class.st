"I am signalled by a failed assertion in a TestCase. I am an Exception rather than an Error so
that a test's own handlers for Error do not intercept me, and TestResult can tell failures from
errors. I am not resumable; unhandled, I behave like an Error."
Class {
	#name : #TestFailure,
	#superclass : #Exception,
	#escapeSchema : { #tag : #TestFailure, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'SUnit'
}

{ #category : #testing }
TestFailure >> isResumable [
	^ false
]

{ #category : #'handler control' }
TestFailure >> defaultAction [
	<primitive: #unhandledException>
	self primitiveFailed
]
