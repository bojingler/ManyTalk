"Fixture of ConformanceFailureExitTest: an actor whose turns fail, with a cleanup block that would save them."
Class {
	#name : #ConformanceFailingActor,
	#superclass : #IdentityObject,
	#category : 'Conformance-Transactions'
}

{ #category : #'instance creation' }
ConformanceFailingActor class >> newActorBehaviour: anObject [
	^ self new
]

{ #category : #requests }
ConformanceFailingActor >> failReturning [
	[ ZeroDivide signal ] ifCurtailed: [ ^ #saved ].
	^ #late
]

{ #category : #requests }
ConformanceFailingActor >> failTwice [
	^ [ [ ZeroDivide signal ] ensure: [ KeyNotFound signal ] ] on: KeyNotFound do: [ :e | e return: #saved ]
]

{ #category : #requests }
ConformanceFailingActor >> alive [
	^ #alive
]
