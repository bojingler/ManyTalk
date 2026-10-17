"I am the abstract superclass of True and False, the classes of the two boolean values. The
conditional messages ifTrue:, ifFalse:, and:, or: are real methods here so that a non-literal
block argument works; the compiler inlines them when the argument is a literal block."
Class {
	#name : #Boolean,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
Boolean class >> new [
	^ self shouldNotImplement
]

{ #category : #controlling }
Boolean >> ifTrue: aBlock [
	self subclassResponsibility
]

{ #category : #controlling }
Boolean >> ifFalse: aBlock [
	self subclassResponsibility
]

{ #category : #controlling }
Boolean >> ifTrue: trueBlock ifFalse: falseBlock [
	self subclassResponsibility
]

{ #category : #controlling }
Boolean >> ifFalse: falseBlock ifTrue: trueBlock [
	^ self ifTrue: trueBlock ifFalse: falseBlock
]

{ #category : #controlling }
Boolean >> and: aBlock [
	self subclassResponsibility
]

{ #category : #controlling }
Boolean >> or: aBlock [
	self subclassResponsibility
]

{ #category : #'logical operations' }
Boolean >> & aBoolean [
	self subclassResponsibility
]

{ #category : #'logical operations' }
Boolean >> | aBoolean [
	self subclassResponsibility
]

{ #category : #'logical operations' }
Boolean >> not [
	self subclassResponsibility
]

{ #category : #'logical operations' }
Boolean >> xor: aBoolean [
	^ self ~= aBoolean
]

{ #category : #'logical operations' }
Boolean >> eqv: aBoolean [
	^ self = aBoolean
]
