"I describe the single value nil, the default content of every uninitialised slot. nil is a
value with no fields: it is trivially immutable, hashable and shareable across every boundary,
and nil == nil holds by value equality. Sending new to me is an error. nil is my only instance by
definition (the administrator's decision D190): basicNew, basicNew: and fromFields: refuse a
second, every copy answers nil itself, an image carrying another is refused, and I take no
subclass, whose instance would inherit isNil answering as nil while every inlined ifNil: and the
identity test take it for another object; a class that wants my protocol copies it into a hierarchy
of its own. So a reference is never nil but nil's own word, which the == nil fast path of both
executors relies on."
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
	"A send with a literal block compiles to an identity test with nil, never reaching me (ADR-004's
	amendment of slice WS-K90); I run for a block held in a variable and for perform:."
	^ aBlock value
]

{ #category : #testing }
UndefinedObject >> ifNotNil: aBlock [
	"A send with a literal block compiles to an identity test with nil, never reaching me (ADR-004's
	amendment of slice WS-K90); I run for a block held in a variable and for perform:."
	^ self
]

{ #category : #testing }
UndefinedObject >> ifNil: nilBlock ifNotNil: notNilBlock [
	"A send with a literal block compiles to an identity test with nil, never reaching me (ADR-004's
	amendment of slice WS-K90); I run for a block held in a variable and for perform:."
	^ nilBlock value
]

{ #category : #testing }
UndefinedObject >> ifNotNil: notNilBlock ifNil: nilBlock [
	"Pharo's order of ifNil:ifNotNil: (slice WS-L1a). A send with literal blocks compiles to an
	identity test with nil, never reaching me (ADR-004's amendment of slice WS-K90); I run for a
	block held in a variable and for perform:."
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
