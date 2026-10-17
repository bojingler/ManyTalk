"I describe the value true, the only instance of my class. true is a value without fields, so
it is shareable everywhere and true == true holds by value equality."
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
