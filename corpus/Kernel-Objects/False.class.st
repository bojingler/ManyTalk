"I describe the value false, the only instance of my class. false is a value without fields, so
it is shareable everywhere and false == false holds by value equality. My one instance is the only
one by definition (the administrator's decision D190): basicNew, basicNew: and fromFields: refuse a
second, every copy answers false itself, an image carrying another is refused, and I take no
subclass, whose instance would inherit ifTrue: answering as a Boolean while every inlined site and
the identity test take it for another object; a class that wants my protocol copies it into a
hierarchy of its own."
Class {
	#name : #False,
	#superclass : #Boolean,
	#kind : #value,
	#fields : [ ],
	#category : 'Kernel-Objects'
}

{ #category : #controlling }
False >> ifTrue: aBlock [
	^ nil
]

{ #category : #controlling }
False >> ifFalse: aBlock [
	^ aBlock value
]

{ #category : #controlling }
False >> ifTrue: trueBlock ifFalse: falseBlock [
	^ falseBlock value
]

{ #category : #controlling }
False >> and: aBlock [
	^ false
]

{ #category : #controlling }
False >> or: aBlock [
	^ aBlock value
]

{ #category : #'logical operations' }
False >> & aBoolean [
	^ false
]

{ #category : #'logical operations' }
False >> | aBoolean [
	^ aBoolean
]

{ #category : #'logical operations' }
False >> not [
	^ true
]

{ #category : #printing }
False >> printOn: aStream [
	aStream nextPutAll: 'false'
]
