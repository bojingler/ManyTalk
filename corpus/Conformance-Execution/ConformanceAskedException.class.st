"Fixture of ConformanceResumabilityTest: an exception that computes whether it can be resumed, with a
block of the test, and counts how often it was asked."
Class {
	#name : #ConformanceAskedException,
	#superclass : #Exception,
	#instVars : [ 'answer', 'asked' ],
	#category : 'Conformance-Execution'
}

{ #category : #'instance creation' }
ConformanceAskedException class >> answering: aBlock [
	^ self new setAnswer: aBlock; yourself
]

{ #category : #initialization }
ConformanceAskedException >> setAnswer: aBlock [
	answer := aBlock.
	asked := 0
]

{ #category : #accessing }
ConformanceAskedException >> answer: aBlock [
	answer := aBlock
]

{ #category : #accessing }
ConformanceAskedException >> asked [
	^ asked
]

{ #category : #testing }
ConformanceAskedException >> isResumable [
	asked := asked + 1.
	^ answer value
]

{ #category : #testing }
ConformanceAskedException >> inheritedAnswer [
	"What a super send of the selector answers."
	^ super isResumable
]
