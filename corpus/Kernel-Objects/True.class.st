"I describe the value true, the only instance of my class. true is a value without fields, so
it is shareable everywhere and true == true holds by value equality. My one instance is the only
one by definition (the administrator's decision D190): basicNew, basicNew: and fromFields: refuse a
second, every copy answers true itself, an image carrying another is refused, and I take no
subclass, whose instance would inherit ifTrue: answering as a Boolean while every inlined site and
the identity test take it for another object; a class that wants my protocol copies it into a
hierarchy of its own."
Class {
	#name : #True,
	#superclass : #Boolean,
	#kind : #value,
	#fields : [ ],
	#category : 'Kernel-Objects'
}

{ #category : #controlling }
True >> ifTrue: aBlock [
	^ aBlock value
]

{ #category : #controlling }
True >> ifFalse: aBlock [
	^ nil
]

{ #category : #controlling }
True >> ifTrue: trueBlock ifFalse: falseBlock [
	^ trueBlock value
]

{ #category : #controlling }
True >> and: aBlock [
	^ aBlock value
]

{ #category : #controlling }
True >> or: aBlock [
	^ true
]

{ #category : #'logical operations' }
True >> & aBoolean [
	^ aBoolean
]

{ #category : #'logical operations' }
True >> | aBoolean [
	^ true
]

{ #category : #'logical operations' }
True >> not [
	^ false
]

{ #category : #printing }
True >> printOn: aStream [
	aStream nextPutAll: 'true'
]
