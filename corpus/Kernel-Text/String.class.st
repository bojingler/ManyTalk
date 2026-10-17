"I am an immutable sequence of Characters, a value of the privileged #text domain (spec §1.8,
ADR-004): two strings are equal exactly when they hold the same characters, and 'abc' ~= #abc
because Symbol has its own domain. The literal 'text' denotes a String. My representation
(encoding, indexing structure) belongs to the runtime; at: and size are primitives. Mutable text
is built with StringBuilder, and every derived string (collect:, copyFrom:to:, , reversed,
asUppercase) is a fresh value produced by a builder. Ordering (<, <=, >, >=) compares code
points lexicographically and is a separate protocol from equality."
Class {
	#name : #String,
	#superclass : #ValueSequence,
	#kind : #value,
	#domain : #text,
	#type : #variableByte,
	#category : 'Kernel-Text'
}

{ #category : #'instance creation' }
String class >> new [
	"The empty string."
	^ ''
]

{ #category : #'instance creation' }
String class >> with: aCharacter [
	^ StringBuilder new nextPut: aCharacter; contents
]

{ #category : #'instance creation' }
String class >> withAll: aCollection [
	| builder |
	builder := StringBuilder new.
	aCollection do: [ :each | builder nextPut: each ].
	^ builder contents
]

{ #category : #'instance creation' }
String class >> cr [
	^ self with: Character cr
]

{ #category : #'instance creation' }
String class >> tab [
	^ self with: Character tab
]

{ #category : #'instance creation' }
String class >> space [
	^ self with: Character space
]

{ #category : #accessing }
String >> at: index [
	"The Character at index (1-based); SubscriptOutOfBounds otherwise."
	<primitive: #stringAt>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #accessing }
String >> size [
	"The number of Characters."
	<primitive: #stringSize>
	self primitiveFailed
]

{ #category : #accessing }
String >> species [
	^ String
]

{ #category : #comparing }
String >> compare: aString [
	"-1, 0 or 1 by code-point order, shorter prefix first."
	| limit |
	limit := self size min: aString size.
	1 to: limit do: [ :index |
		| a b |
		a := (self at: index) codePoint.
		b := (aString at: index) codePoint.
		a < b ifTrue: [ ^ -1 ].
		a > b ifTrue: [ ^ 1 ] ].
	self size < aString size ifTrue: [ ^ -1 ].
	self size > aString size ifTrue: [ ^ 1 ].
	^ 0
]

{ #category : #comparing }
String >> < aString [
	^ (self compare: aString) < 0
]

{ #category : #comparing }
String >> <= aString [
	^ (self compare: aString) <= 0
]

{ #category : #comparing }
String >> > aString [
	^ (self compare: aString) > 0
]

{ #category : #comparing }
String >> >= aString [
	^ (self compare: aString) >= 0
]

{ #category : #comparing }
String >> sameAs: aString [
	^ self asLowercase = aString asLowercase
]

{ #category : #testing }
String >> isString [
	^ true
]

{ #category : #testing }
String >> includesSubstring: aString [
	^ (self indexOfSubstring: aString) > 0
]

{ #category : #accessing }
String >> indexOfSubstring: aString [
	| limit |
	aString isEmpty ifTrue: [ ^ 1 ].
	limit := self size - aString size + 1.
	1 to: limit do: [ :start |
		((self copyFrom: start to: start + aString size - 1) = aString) ifTrue: [ ^ start ] ].
	^ 0
]

{ #category : #enumerating }
String >> collect: aBlock [
	"A String of the Characters answered by aBlock."
	| builder |
	builder := StringBuilder new.
	self do: [ :each | builder nextPut: (aBlock value: each) ].
	^ builder contents
]

{ #category : #converting }
String >> asString [
	^ self
]

{ #category : #converting }
String >> asSymbol [
	"The Symbol with the receiver's characters."
	<primitive: #stringAsSymbol>
	self primitiveFailed
]

{ #category : #converting }
String >> asByteArray [
	"The UTF-8 encoding of the receiver."
	<primitive: #stringEncodeUtf8>
	self primitiveFailed
]

{ #category : #converting }
String >> utf8Encoded [
	^ self asByteArray
]

{ #category : #converting }
String >> asUppercase [
	^ self collect: [ :each | each asUppercase ]
]

{ #category : #converting }
String >> asLowercase [
	^ self collect: [ :each | each asLowercase ]
]

{ #category : #converting }
String >> asInteger [
	"The Integer denoted by the leading decimal digits (optional -), or nil."
	| var value var sign var index |
	index := 1.
	sign := 1.
	(self notEmpty and: [ self first = $- ]) ifTrue: [ sign := -1. index := 2 ].
	(index <= self size and: [ (self at: index) isDigit ]) ifFalse: [ ^ nil ].
	value := 0.
	[ index <= self size and: [ (self at: index) isDigit ] ] whileTrue: [
		value := value * 10 + (self at: index) digitValue.
		index := index + 1 ].
	^ value * sign
]

{ #category : #converting }
String >> asNumber [
	^ self asInteger
]

{ #category : #converting }
String >> trimmed [
	| var start var stop |
	start := 1.
	stop := self size.
	[ start <= stop and: [ (self at: start) isSeparator ] ] whileTrue: [ start := start + 1 ].
	[ stop >= start and: [ (self at: stop) isSeparator ] ] whileTrue: [ stop := stop - 1 ].
	^ self copyFrom: start to: stop
]

{ #category : #converting }
String >> substrings: separators [
	"The maximal runs of characters not in separators, as an Array of Strings."
	| result builder |
	result := OrderedCollection new.
	builder := StringBuilder new.
	self do: [ :each |
		(separators includes: each)
			ifTrue: [ builder size > 0 ifTrue: [ result add: builder contents. builder reset ] ]
			ifFalse: [ builder nextPut: each ] ].
	builder size > 0 ifTrue: [ result add: builder contents ].
	^ result asArray
]

{ #category : #converting }
String >> substrings [
	^ self substrings: (String withAll: (Array with: Character space with: Character tab with: Character cr with: Character lf))
]

{ #category : #accessing }
String >> numArgs [
	"The number of arguments of the selector the receiver spells, or -1 if it is not a selector."
	| colons |
	self isEmpty ifTrue: [ ^ -1 ].
	self first isLetter ifFalse: [ ^ 1 ].
	colons := self count: [ :each | each = $: ].
	^ colons
]

{ #category : #printing }
String >> printOn: aStream [
	aStream nextPut: $'.
	self do: [ :each |
		each = $' ifTrue: [ aStream nextPut: each ].
		aStream nextPut: each ].
	aStream nextPut: $'
]

{ #category : #printing }
String >> displayString [
	^ self
]

{ #category : #printing }
String >> displayOn: aStream [
	aStream nextPutAll: self
]
