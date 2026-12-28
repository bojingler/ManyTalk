"For SendMadeAgainTest: I answer what I do not understand with who was asked, and with how many arguments."
Class {
	#name : #SendMadeAgainFixture,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #reflection }
SendMadeAgainFixture >> doesNotUnderstand: aMessage [
	^ { self. aMessage arguments size }
]
