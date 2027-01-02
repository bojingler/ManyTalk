"Fixture of RemoteStandInTest: a remote object whose class has an actor's protocol of its own."
Class {
	#name : #RemoteChoosyFixture,
	#superclass : #RemoteServedFixture,
	#category : 'Kernel-Tests'
}

{ #category : #testing }
RemoteChoosyFixture >> acceptsActorMessage: aSelector [
	^ aSelector == #balance
]

{ #category : #accessing }
RemoteChoosyFixture >> secret [
	^ 8
]
