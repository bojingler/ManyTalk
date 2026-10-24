"Fixture of PackageManagerTest (ADR-021 C.1, C.2): an identity class whose method dictionaries
the manager changes — the test saves and removes probe on my instance side and classProbe on my
class side through PackageManager apply: — so the changes the manager applies and publishes name
a class nothing else touches. I define nothing the tests rely on but my name."
Class {
	#name : #PackageManagerFixture,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
PackageManagerFixture >> untouched [
	"A method the tests never change, so the fixture is a class with a method dictionary."
	^ #untouched
]
