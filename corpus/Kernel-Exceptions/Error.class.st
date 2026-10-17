"I am the root of the non-resumable exceptions: a handler may return:, retry or pass, but not
resume:. When nobody handles an Error, defaultAction reports it and terminates the signalling
logical process after its ensure: blocks have run (headless) or hands it to the debugger (under
the development tools); it never returns to the signaller."
Class {
	#name : #Error,
	#superclass : #Exception,
	#escapeSchema : { #tag : #Error, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil }, #causalLimit : 16 },
	#category : 'Kernel-Exceptions'
}

{ #category : #'handler control' }
Error >> defaultAction [
	"Report the receiver through the diagnostics sink and terminate the current logical
	process after running its ensure: blocks (§8.3); under a debugger, open it instead. Never
	returns."
	<primitive: #unhandledException>
	self primitiveFailed
]

{ #category : #testing }
Error >> isResumable [
	^ false
]
