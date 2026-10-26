"A stand-in for SystemFile in the SourcesWriter tests (slice WS-E8.4): files kept in memory, path -> bytes, answering read: (a ByteArray, or an Error for a missing file) and write:contents: (the bytes of a String or ByteArray, or an Error for a path refused with refuse:), and recording every write in order. No file system, no host primitive: the tests drive the writer's editing exactly as manytalk serve --sources-dir drives it over the granted directory."
Class {
	#name : #RecordingFiles,
	#superclass : #IdentityObject,
	#instVars : [ 'contents', 'writes', 'refused' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
RecordingFiles class >> new [
	^ self basicNew initialize
]

{ #category : #initialization }
RecordingFiles >> initialize [
	contents := Dictionary new.
	writes := OrderedCollection new.
	refused := Set new
]

{ #category : #files }
RecordingFiles >> at: aPath put: aString [
	"Put a file in place, as if it were on disk before the writer ran."
	contents at: aPath put: aString utf8Encoded
]

{ #category : #files }
RecordingFiles >> textAt: aPath [
	"The file's text, or nil when there is no such file."
	^ (contents at: aPath ifAbsent: [ ^ nil ]) utf8Decoded
]

{ #category : #files }
RecordingFiles >> refuse: aPath [
	"Refuse every later write of aPath, as the host refuses a path outside its rules."
	refused add: aPath
]

{ #category : #files }
RecordingFiles >> read: aPath [
	"The file's bytes, as SystemFile read: answers them; an Error for a missing file."
	^ contents at: aPath ifAbsent: [ self error: 'cannot read the file ', aPath ]
]

{ #category : #files }
RecordingFiles >> write: aPath contents: aStringOrByteArray [
	"Replace the file with the bytes of aStringOrByteArray and answer their count, as SystemFile write:contents: does; an Error for a refused path."
	| bytes |
	(refused includes: aPath) ifTrue: [ ^ self error: 'cannot write the file ', aPath ].
	bytes := aStringOrByteArray asByteArray.
	contents at: aPath put: bytes.
	writes add: aPath.
	^ bytes size
]

{ #category : #accessing }
RecordingFiles >> writes [
	"The paths written, in order."
	^ writes asArray
]
