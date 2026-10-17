"I am the class of the global Smalltalk, the dictionary of global bindings (classes and the
well-known globals Processor, Transcript, Smalltalk). Bindings are runtime metadata (spec §4.9)
shared by every process; at:put: is the synchronised binding-modification protocol of §1.10 and
§28.3: it rebinds a name without altering the objects bound before, is a code-modification
boundary, and is forbidden inside a transaction. Reads are ordinary shared managed-memory reads."
Class {
	#name : #SystemDictionary,
	#superclass : #IdentityObject,
	#category : 'System'
}

{ #category : #accessing }
SystemDictionary >> at: aSymbol [
	^ self at: aSymbol ifAbsent: [ KeyNotFound signalFor: aSymbol ]
]

{ #category : #accessing }
SystemDictionary >> at: aSymbol ifAbsent: aBlock [
	^ (self includesKey: aSymbol) ifTrue: [ self primAt: aSymbol ] ifFalse: [ aBlock value ]
]

{ #category : #accessing }
SystemDictionary >> at: aSymbol put: anObject [
	"Bind aSymbol to anObject, creating the binding when needed (§1.10). Fails with
	TransactionEffectError inside a transaction."
	<primitive: #globalAtPut>
	^ self error: 'cannot bind ', aSymbol printString
]

{ #category : #accessing }
SystemDictionary >> includesKey: aSymbol [
	<primitive: #globalIncludesKey>
	self primitiveFailed
]

{ #category : #accessing }
SystemDictionary >> keys [
	"The bound names, as an Array of Symbols."
	<primitive: #globalKeys>
	self primitiveFailed
]

{ #category : #accessing }
SystemDictionary >> classNamed: aSymbol [
	"The class bound to aSymbol, or nil."
	| value |
	value := self at: aSymbol ifAbsent: [ ^ nil ].
	^ value isClass ifTrue: [ value ] ifFalse: [ nil ]
]

{ #category : #private }
SystemDictionary >> primAt: aSymbol [
	<primitive: #globalAt>
	^ KeyNotFound signalFor: aSymbol
]

{ #category : #printing }
SystemDictionary >> printOn: aStream [
	aStream nextPutAll: 'Smalltalk'
]
