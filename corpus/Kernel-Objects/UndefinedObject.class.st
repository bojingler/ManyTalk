"I describe the single value nil, the default content of every uninitialised slot. nil is a
value with no fields: it is trivially immutable, hashable and shareable across every boundary,
and nil == nil holds by value equality. Sending new to me is an error."
Class {
	#name : #UndefinedObject,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ ],
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
UndefinedObject class >> new [
	^ self shouldNotImplement
]

{ #category : #testing }
UndefinedObject >> isNil [
	^ true
]

{ #category : #testing }
UndefinedObject >> notNil [
	^ false
]

{ #category : #testing }
UndefinedObject >> ifNil: aBlock [
	^ aBlock value
]

{ #category : #testing }
UndefinedObject >> ifNotNil: aBlock [
	^ self
]

{ #category : #testing }
UndefinedObject >> ifNil: nilBlock ifNotNil: notNilBlock [
	^ nilBlock value
]

{ #category : #testing }
UndefinedObject >> ifNotNil: notNilBlock ifNil: nilBlock [
	"Pharo's order of ifNil:ifNotNil: (slice WS-L1a)."
	^ nilBlock value
]

{ #category : #testing }
UndefinedObject >> isEmptyOrNil [
	^ true
]

{ #category : #printing }
UndefinedObject >> printOn: aStream [
	aStream nextPutAll: 'nil'
]
