"Fixture (F-34.3-720): a failure whose class overrides what a handler or a program asks to find out
whether it is meant. Each such method passes the checkpoint #applicationAsked. handles: and isKindOf:
answer as if it were not meant; inheritsFrom: answers what is so, as others ask every class."
Class {
	#name : #ConformancePlanWitness,
	#superclass : #Error,
	#category : 'Conformance-Structured'
}

{ #category : #'handler selection' }
ConformancePlanWitness class >> handles: anException [
	Checkpoint reach: #applicationAsked.
	^ false
]

{ #category : #testing }
ConformancePlanWitness class >> inheritsFrom: aClass [
	Checkpoint reach: #applicationAsked.
	^ super inheritsFrom: aClass
]

{ #category : #testing }
ConformancePlanWitness >> isKindOf: aClass [
	Checkpoint reach: #applicationAsked.
	^ false
]
