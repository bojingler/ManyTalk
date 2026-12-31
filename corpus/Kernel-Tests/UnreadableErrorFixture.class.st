"Fixture of FailedChildrenTest: an Error whose text cannot be asked for."
Class {
	#name : #UnreadableErrorFixture,
	#superclass : #Error,
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
UnreadableErrorFixture >> messageText [
	^ KeyNotFound signal: 'no text'
]
