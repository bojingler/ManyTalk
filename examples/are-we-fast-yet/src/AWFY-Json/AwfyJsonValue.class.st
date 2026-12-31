"Something that a JSON text says: an object, an array, a number, a string, or true, false and null.
Ported from Json/JsonValue.som of ""Are We Fast Yet"", based on the Java library minimal-json: Copyright (c) 2013, 2014
EclipseSource (MIT; LICENSES.md)."
Class {
	#name : #AwfyJsonValue,
	#superclass : #IdentityObject,
	#category : 'AWFY-Json'
}

{ #category : #testing }
AwfyJsonValue >> isObject [
	^ false
]

{ #category : #testing }
AwfyJsonValue >> isArray [
	^ false
]

{ #category : #testing }
AwfyJsonValue >> isNumber [
	^ false
]

{ #category : #testing }
AwfyJsonValue >> isString [
	^ false
]

{ #category : #testing }
AwfyJsonValue >> isBoolean [
	^ false
]

{ #category : #testing }
AwfyJsonValue >> isTrue [
	^ false
]

{ #category : #testing }
AwfyJsonValue >> isFalse [
	^ false
]

{ #category : #testing }
AwfyJsonValue >> isNull [
	^ false
]

{ #category : #converting }
AwfyJsonValue >> asObject [
	self error: 'Unsupported operation, not an object: ' , self printString
]

{ #category : #converting }
AwfyJsonValue >> asArray [
	self error: 'Unsupported operation, not an array: ' , self printString
]
