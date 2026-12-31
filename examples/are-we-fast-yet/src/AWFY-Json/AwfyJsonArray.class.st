"An array of a JSON text.
Ported from Json/JsonArray.som of ""Are We Fast Yet"", based on the Java library minimal-json: Copyright (c) 2013, 2014
EclipseSource (MIT; LICENSES.md)."
Class {
	#name : #AwfyJsonArray,
	#superclass : #AwfyJsonValue,
	#instVars : [ #values ],
	#category : 'AWFY-Json'
}

{ #category : #initialization }
AwfyJsonArray >> initialize [
	values := SomVector new
]

{ #category : #adding }
AwfyJsonArray >> add: value [
	value isNil ifTrue: [ self error: 'value is null' ].
	values append: value
]

{ #category : #accessing }
AwfyJsonArray >> size [
	^ values size
]

{ #category : #accessing }
AwfyJsonArray >> at: index [
	^ values at: index
]

{ #category : #testing }
AwfyJsonArray >> isArray [
	^ true
]

{ #category : #converting }
AwfyJsonArray >> asArray [
	^ self
]
