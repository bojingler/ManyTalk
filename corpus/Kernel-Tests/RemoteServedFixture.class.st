"Fixture of RemoteStandInTest: a remote object whose route writes down what goes to the home. The home of a stand-in on timeline 0 can't be
reached."
Class {
	#name : #RemoteServedFixture,
	#superclass : #RemoteObject,
	#classVars : [ 'Log' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
RemoteServedFixture class >> initialize [
	"One slot with an Array of the selectors."
	Log := SharedStorage size: 1 initial: #()
]

{ #category : #forwarding }
RemoteServedFixture class >> sentDuring: aBlock [
	"The selectors that have gone to the home while aBlock ran."
	Log at: 1 put: #().
	aBlock value.
	^ Log at: 1
]

{ #category : #forwarding }
RemoteServedFixture class >> remoteForward: aSelector arguments: anArray to: aStandIn [
	"What the home answers, out of a resident."
	Log at: 1 put: ((Log at: 1) , { aSelector }) asReadOnlyCopy.
	aStandIn timeline = 0 ifTrue: [ ^ Error signal: 'no home for ' , aSelector ].
	^ self basicNew perform: aSelector withArguments: anArray
]

{ #category : #accessing }
RemoteServedFixture >> balance [
	^ 7
]
