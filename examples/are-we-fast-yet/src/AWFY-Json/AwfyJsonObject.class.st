"An object of a JSON text: names, and a value for each.
Ported from Json/JsonObject.som of ""Are We Fast Yet"", based on the Java library minimal-json: Copyright (c) 2013, 2014
EclipseSource (MIT; LICENSES.md)."
Class {
	#name : #AwfyJsonObject,
	#superclass : #AwfyJsonValue,
	#instVars : [ #names, #values, #table ],
	#category : 'AWFY-Json'
}

{ #category : #initialization }
AwfyJsonObject >> initialize [
	names := SomVector new.
	values := SomVector new.
	table := AwfyJsonHashIndexTable new
]

{ #category : #adding }
AwfyJsonObject >> add: name with: aJsonValue [
	name isNil ifTrue: [ self error: 'name is null' ].
	aJsonValue isNil ifTrue: [ self error: 'aJsonValue is null' ].
	table at: name put: names size + 1.
	names append: name.
	values append: aJsonValue
]

{ #category : #accessing }
AwfyJsonObject >> at: name [
	| index |
	name isNil ifTrue: [ self error: 'name is null' ].
	index := self indexOf: name.
	^ index = 0 ifTrue: [ nil ] ifFalse: [ values at: index ]
]

{ #category : #accessing }
AwfyJsonObject >> size [
	^ names size
]

{ #category : #testing }
AwfyJsonObject >> isEmpty [
	^ names isEmpty
]

{ #category : #testing }
AwfyJsonObject >> isObject [
	^ true
]

{ #category : #converting }
AwfyJsonObject >> asObject [
	^ self
]

{ #category : #private }
AwfyJsonObject >> indexOf: name [
	| index |
	index := table at: name.
	(index ~= 0 and: [ name = (names at: index) ]) ifTrue: [ ^ index ].
	^ self error: 'not implemented'
]
