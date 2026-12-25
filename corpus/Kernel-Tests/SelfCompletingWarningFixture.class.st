"An exception whose default action sends it a completion, the operation I was made with: a block
taking me (ExceptionProtocolTest). The default action runs because no handler took me, so none is
running: a completion that needs one signals CannotReturn, resignalAs: among them, and resume:,
which needs only the signal, works (§5.5.5, §5.5.6)."
Class {
	#name : #SelfCompletingWarningFixture,
	#superclass : #Warning,
	#instVars : [
		'operation'
	],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
SelfCompletingWarningFixture class >> operation: aBlock [
	^ self new setOperation: aBlock
]

{ #category : #private }
SelfCompletingWarningFixture >> setOperation: aBlock [
	operation := aBlock
]

{ #category : #'handler control' }
SelfCompletingWarningFixture >> defaultAction [
	^ operation value: self
]
