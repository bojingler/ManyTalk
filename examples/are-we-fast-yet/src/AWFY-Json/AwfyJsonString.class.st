"A string of a JSON text.
Ported from Json/JsonString.som of ""Are We Fast Yet"", based on the Java library minimal-json: Copyright (c) 2013, 2014
EclipseSource (MIT; LICENSES.md)."
Class {
	#name : #AwfyJsonString,
	#superclass : #AwfyJsonValue,
	#instVars : [ #string ],
	#category : 'AWFY-Json'
}

{ #category : #initialization }
AwfyJsonString >> initialize: aString [
	string := aString
]

{ #category : #testing }
AwfyJsonString >> isString [
	^ true
]
