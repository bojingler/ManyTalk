"I am a disk in memory whose process stops before a change: once changesLeft: changes were made, the next append, replacement, truncation or deletion signals TesseraAuthorityUnavailable and changes nothing. changesLeft: nil lets every change through again, as the next start of the process finds me. failingWith: names another exception to signal, such as the SystemDataError of a process that goes on."
Class {
	#name : #TesseraStoppingDisk,
	#superclass : #TesseraMemoryDisk,
	#instVars : [ 'left', 'failure' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #files }
TesseraStoppingDisk >> append: aPath bytes: someBytes sync: aBoolean [
	self countChange.
	^ super append: aPath bytes: someBytes sync: aBoolean
]

{ #category : #stopping }
TesseraStoppingDisk >> changesLeft: aCountOrNil [
	left := aCountOrNil
]

{ #category : #stopping }
TesseraStoppingDisk >> countChange [
	left isNil ifTrue: [ ^ self ].
	left = 0 ifTrue: [ ^ (failure ifNil: [ TesseraAuthorityUnavailable ]) new signal: 'stopped' ].
	left := left - 1
]

{ #category : #files }
TesseraStoppingDisk >> delete: aPath [
	self countChange.
	^ super delete: aPath
]

{ #category : #files }
TesseraStoppingDisk >> replace: aPath bytes: someBytes [
	self countChange.
	^ super replace: aPath bytes: someBytes
]

{ #category : #files }
TesseraStoppingDisk >> truncate: aPath to: aSize [
	self countChange.
	^ super truncate: aPath to: aSize
]

{ #category : #stopping }
TesseraStoppingDisk >> failingWith: anExceptionClass [
	failure := anExceptionClass
]
