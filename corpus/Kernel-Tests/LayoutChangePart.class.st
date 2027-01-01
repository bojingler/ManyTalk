"Fixture of LayoutChangeTest: a part of an object that is copied. It evaluates a block once, when a deep
copy has made its copy, for a change that comes in the middle of the whole."
Class {
	#name : #LayoutChangePart,
	#superclass : #IdentityObject,
	#instVars : [ 'name', 'action' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
LayoutChangePart class >> named: aSymbol [
	^ self new setName: aSymbol
]

{ #category : #accessing }
LayoutChangePart >> name [
	^ name
]

{ #category : #accessing }
LayoutChangePart >> whenCopied: aBlock [
	action := aBlock
]

{ #category : #initialization }
LayoutChangePart >> setName: aSymbol [
	name := aSymbol
]

{ #category : #copying }
LayoutChangePart >> deepCopyIn: copies [
	| copy block |
	block := action.
	action := nil.
	copy := super deepCopyIn: copies.
	block ifNotNil: [ block value ].
	^ copy
]
