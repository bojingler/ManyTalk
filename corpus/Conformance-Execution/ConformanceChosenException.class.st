"I am the exception of the restart tests whose resumability and default action a test chooses: the
kernel has no class that is not resumable and whose default action returns."
Class {
	#name : #ConformanceChosenException,
	#superclass : #Exception,
	#instVars : [ 'resumable', 'action' ],
	#category : 'Conformance-Execution'
}

{ #category : #'instance creation' }
ConformanceChosenException class >> resumable: aBoolean defaultAction: aBlock [
	"aBlock takes the exception or nothing."
	^ self new setResumable: aBoolean action: aBlock
]

{ #category : #initialization }
ConformanceChosenException >> setResumable: aBoolean action: aBlock [
	resumable := aBoolean.
	action := aBlock
]

{ #category : #testing }
ConformanceChosenException >> isResumable [
	^ resumable
]

{ #category : #'handler control' }
ConformanceChosenException >> defaultAction [
	^ action cull: self
]
