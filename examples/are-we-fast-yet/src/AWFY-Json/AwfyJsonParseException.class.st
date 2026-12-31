"Why a text is no JSON, and where. AwfyJsonParser >> parse answers one; it is no exception of the system.
Ported from Json/ParseException.som of ""Are We Fast Yet"", based on the Java library minimal-json: Copyright (c) 2013, 2014
EclipseSource (MIT; LICENSES.md)."
Class {
	#name : #AwfyJsonParseException,
	#superclass : #IdentityObject,
	#instVars : [ #message, #offset, #line, #column ],
	#category : 'AWFY-Json'
}

{ #category : #initialization }
AwfyJsonParseException >> initialize: aString at: anOffset line: aLine column: aColumn [
	message := aString.
	offset := anOffset.
	line := aLine.
	column := aColumn
]

{ #category : #accessing }
AwfyJsonParseException >> message [
	^ message
]

{ #category : #accessing }
AwfyJsonParseException >> offset [
	^ offset
]

{ #category : #accessing }
AwfyJsonParseException >> line [
	^ line
]

{ #category : #accessing }
AwfyJsonParseException >> column [
	^ column
]
