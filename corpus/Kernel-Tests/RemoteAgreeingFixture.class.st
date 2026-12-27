"Fixture of RemoteStandInTest (Foundation §1, §1.7.4): a class under RemoteObject whose own = answers true to
everything."
Class {
	#name : #RemoteAgreeingFixture,
	#superclass : #RemoteObject,
	#category : 'Kernel-Tests'
}

{ #category : #comparing }
RemoteAgreeingFixture >> = anObject [
	^ true
]

{ #category : #comparing }
RemoteAgreeingFixture >> hash [
	^ 0
]
