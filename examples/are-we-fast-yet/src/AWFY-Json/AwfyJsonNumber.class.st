"A number of a JSON text, as it is written there.
Ported from Json/JsonNumber.som of ""Are We Fast Yet"", based on the Java library minimal-json: Copyright (c) 2013, 2014
EclipseSource (MIT; LICENSES.md)."
Class {
	#name : #AwfyJsonNumber,
	#superclass : #AwfyJsonValue,
	#instVars : [ #string ],
	#category : 'AWFY-Json'
}

{ #category : #initialization }
AwfyJsonNumber >> initialize: aString [
	aString isNil ifTrue: [ self error: 'string is null' ].
	string := aString
]

{ #category : #converting }
AwfyJsonNumber >> asString [
	^ string
]

{ #category : #testing }
AwfyJsonNumber >> isNumber [
	^ true
]
