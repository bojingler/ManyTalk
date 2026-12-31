"One of the words true, false and null. Each process that reads JSON has three of its own.
Ported from Json/JsonLiteral.som of ""Are We Fast Yet"", based on the Java library minimal-json: Copyright (c) 2013, 2014
EclipseSource (MIT; LICENSES.md)."
Class {
	#name : #AwfyJsonLiteral,
	#superclass : #AwfyJsonValue,
	#instVars : [ #value, #isNull, #isTrue, #isFalse ],
	#classVars : [ 'local NullLiteral := [ AwfyJsonLiteral new initialize: ''null'' ]', 'local TrueLiteral := [ AwfyJsonLiteral new initialize: ''true'' ]', 'local FalseLiteral := [ AwfyJsonLiteral new initialize: ''false'' ]' ],
	#category : 'AWFY-Json'
}

{ #category : #constants }
AwfyJsonLiteral class >> nullLiteral [
	^ NullLiteral
]

{ #category : #constants }
AwfyJsonLiteral class >> trueLiteral [
	^ TrueLiteral
]

{ #category : #constants }
AwfyJsonLiteral class >> falseLiteral [
	^ FalseLiteral
]

{ #category : #initialization }
AwfyJsonLiteral >> initialize: aString [
	value := aString.
	isNull := 'null' = aString.
	isTrue := 'true' = aString.
	isFalse := 'false' = aString
]

{ #category : #converting }
AwfyJsonLiteral >> asString [
	^ value
]

{ #category : #testing }
AwfyJsonLiteral >> isNull [
	^ isNull
]

{ #category : #testing }
AwfyJsonLiteral >> isTrue [
	^ isTrue
]

{ #category : #testing }
AwfyJsonLiteral >> isFalse [
	^ isFalse
]

{ #category : #testing }
AwfyJsonLiteral >> isBoolean [
	^ isTrue | isFalse
]
