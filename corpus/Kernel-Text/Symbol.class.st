"I am an immutable sequence of Characters used as a selector or an atom, a value of the
privileged #symbol domain (spec §1.8): equal exactly when the characters are equal, which is why
symbols are identical exactly when equal and make ideal identity-dictionary keys. The literal
#foo denotes a Symbol; #foo ~= 'foo' because String is a different domain. The runtime may intern
symbols as an optimisation; interning is not observable. A Symbol answers value: and
value:value: by performing itself, so collect: #name works."
Class {
	#name : #Symbol,
	#superclass : #String,
	#kind : #value,
	#domain : #symbol,
	#type : #variableByte,
	#category : 'Kernel-Text'
}

{ #category : #'instance creation' }
Symbol class >> new [
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
Symbol class >> with: aCharacter [
	^ (String with: aCharacter) asSymbol
]

{ #category : #'instance creation' }
Symbol class >> withAll: aCollection [
	^ (String withAll: aCollection) asSymbol
]

{ #category : #testing }
Symbol >> isSymbol [
	^ true
]

{ #category : #converting }
Symbol >> asSymbol [
	^ self
]

{ #category : #converting }
Symbol >> asString [
	"The String with the receiver's characters."
	<primitive: #symbolAsString>
	self primitiveFailed
]

{ #category : #evaluating }
Symbol >> value: anObject [
	^ anObject perform: self
]

{ #category : #evaluating }
Symbol >> value: anObject value: anArgument [
	^ anObject perform: self with: anArgument
]

{ #category : #printing }
Symbol >> printOn: aStream [
	"A # and my characters, in quotes unless all are A to Z, digits, : and _."
	aStream nextPut: $#.
	(self isEmpty or: [ self anySatisfy: [ :each | ((each codePoint < 128 and: [ each isAlphaNumeric ]) or: [ each = $: or: [ each = $_ ] ]) not ] ])
		ifTrue: [ self asString printOn: aStream ]
		ifFalse: [ aStream nextPutAll: self asString ]
]

{ #category : #printing }
Symbol >> displayString [
	^ self asString
]
