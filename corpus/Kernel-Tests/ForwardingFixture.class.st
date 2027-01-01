"An ordinary Smalltalk proxy: what Object does not answer for me goes to my target, by a doesNotUnderstand: of my own. Where the kernel
refuses an argument that does not answer a message, it takes me, whose class has no method for it either (InvalidArgument class >> isAnswerOf:to:)."
Class {
	#name : #ForwardingFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'target' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ForwardingFixture class >> to: anObject [
	^ self new setTarget: anObject
]

{ #category : #initialization }
ForwardingFixture >> setTarget: anObject [
	target := anObject
]

{ #category : #'error handling' }
ForwardingFixture >> doesNotUnderstand: aMessage [
	^ aMessage sendTo: target
]
