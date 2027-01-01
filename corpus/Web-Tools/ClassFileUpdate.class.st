"One file of a class that the sources' writer (SourcesWriter) brings to what the image holds: the class's own file, or a package's extension file of it. I keep what has come of it, since a method that changes its file is written into the new one before it is taken out of the old one:

- missed — the keys, { side. selector } each, of the methods that the file still lacks or has in an older form since it could not be written; nil for every one and the header; empty once it is written.
- staying — the keys of the methods that the file still has and that belong to another one."
Class {
	#name : #ClassFileUpdate,
	#superclass : #IdentityObject,
	#instVars : [ 'subject', 'kind', 'package', 'missed', 'staying' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
ClassFileUpdate class >> of: aClass kind: aSymbol package: aPackageName [
	"aSymbol is #class or #extension."
	^ self new setSubject: aClass kind: aSymbol package: aPackageName
]

{ #category : #initialization }
ClassFileUpdate >> setSubject: aClass kind: aSymbol package: aPackageName [
	subject := aClass.
	kind := aSymbol.
	package := aPackageName.
	missed := #().
	staying := #()
]

{ #category : #accessing }
ClassFileUpdate >> subject [
	^ subject
]

{ #category : #accessing }
ClassFileUpdate >> kind [
	^ kind
]

{ #category : #accessing }
ClassFileUpdate >> package [
	^ package
]

{ #category : #accessing }
ClassFileUpdate >> path [
	^ package, '/', (Behavior nameOf: subject) asString, (self isClassFile ifTrue: [ '.class.st' ] ifFalse: [ '.extension.st' ])
]

{ #category : #testing }
ClassFileUpdate >> isClassFile [
	^ kind == #class
]

{ #category : #accessing }
ClassFileUpdate >> missed [
	^ missed
]

{ #category : #accessing }
ClassFileUpdate >> missed: someKeysOrNil [
	missed := someKeysOrNil
]

{ #category : #accessing }
ClassFileUpdate >> finished [
	missed := #()
]

{ #category : #accessing }
ClassFileUpdate >> staying [
	^ staying
]

{ #category : #accessing }
ClassFileUpdate >> staying: someKeys [
	staying := someKeys
]

{ #category : #testing }
ClassFileUpdate >> misses: aKey [
	"Whether the file could not be written with the method aKey names."
	^ missed isNil or: [ missed includes: aKey ]
]

{ #category : #testing }
ClassFileUpdate >> isUnfinished [
	^ missed isNil or: [ missed notEmpty or: [ staying notEmpty ] ]
]
