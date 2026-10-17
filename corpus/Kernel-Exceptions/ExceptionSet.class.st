"I am a set of exception selectors combined with , (ZeroDivide, KeyNotFound): I handle an
exception when any of my members does. Members are exception classes or other ExceptionSets."
Class {
	#name : #ExceptionSet,
	#superclass : #IdentityObject,
	#instVars : [ 'selectors' ],
	#category : 'Kernel-Exceptions'
}

{ #category : #'instance creation' }
ExceptionSet class >> with: firstSelector with: secondSelector [
	^ self new setSelectors: (Array with: firstSelector with: secondSelector)
]

{ #category : #initialization }
ExceptionSet >> setSelectors: anArray [
	selectors := anArray
]

{ #category : #'handler selection' }
ExceptionSet >> handles: anException [
	^ selectors anySatisfy: [ :each | each handles: anException ]
]

{ #category : #'handler selection' }
ExceptionSet >> , anotherExceptionSelector [
	^ self class new setSelectors: (selectors copyWith: anotherExceptionSelector)
]
