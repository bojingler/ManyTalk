"I am the read-only reflective description of a concrete value class's runtime-protected value
descriptor (spec §1.7.1): the class, its representation fields in declaration order, the
equality-key fields, its equality domain, its declared construction constraints and the layout
version. The runtime creates me when the descriptor is established and answers me from
aValueClass valueDescriptor.

I am an immutable-content identity object (H1 tag 1, ADR-002): reads succeed for every
execution, writes fail with ImmutableError. Reflection may inspect me (§1.10) but nothing can
mutate the protected descriptor I describe: changing fields, key, domain or constraints requires
a new concrete class (§28.6).

My slots are the runtime's (mt-values layout, ADR-005): equalityKey holds 0-based field indices
and constraints is an Array parallel to fieldNames; the convenience protocol below answers the
Symbol forms."
Class {
	#name : #ValueDescriptor,
	#superclass : #IdentityObject,
	#instVars : [ 'valueClass', 'fieldNames', 'equalityKey', 'domain', 'constraints', 'version' ],
	#category : 'Kernel-Values'
}

{ #category : #accessing }
ValueDescriptor >> valueClass [
	^ valueClass
]

{ #category : #accessing }
ValueDescriptor >> fieldNames [
	"An Array of Symbols in declaration order."
	^ fieldNames
]

{ #category : #accessing }
ValueDescriptor >> equalityKey [
	"An Array of 0-based field indices in key order; every field by default (§1.7.1)."
	^ equalityKey
]

{ #category : #accessing }
ValueDescriptor >> equalityKeyNames [
	"The key fields as Symbols, in key order."
	^ equalityKey collect: [ :index | fieldNames at: index + 1 ]
]

{ #category : #accessing }
ValueDescriptor >> domain [
	"A SmallInteger identifying a nominal equality domain, or the Symbol of a privileged domain
	(#numeric, #text, #symbol, #bytes, #character; §1.8)."
	^ domain
]

{ #category : #accessing }
ValueDescriptor >> constraints [
	"An Array parallel to fieldNames: the declared constraint Symbol (#number, #integer, #text,
	#value, #identity) of each field, or nil."
	^ constraints
]

{ #category : #accessing }
ValueDescriptor >> constraintFor: aSymbol [
	"The constraint declared for the field named aSymbol, or nil."
	| index |
	index := fieldNames indexOf: aSymbol.
	^ index = 0
		ifTrue: [ nil ]
		ifFalse: [ constraints at: index ]
]

{ #category : #accessing }
ValueDescriptor >> version [
	"The descriptor layout version, or the semantic version of a privileged domain."
	^ version
]

{ #category : #testing }
ValueDescriptor >> isKeyField: aSymbol [
	^ self equalityKeyNames includes: aSymbol
]

{ #category : #printing }
ValueDescriptor >> printOn: aStream [
	aStream nextPutAll: 'ValueDescriptor('; print: valueClass; nextPutAll: ' fields: '; print: fieldNames; nextPutAll: ' key: '; print: self equalityKeyNames; nextPut: $)
]
