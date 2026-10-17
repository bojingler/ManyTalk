"I am the read-only reflective description of a concrete value class's runtime-protected value
descriptor (spec §1.7.1): the class, its representation fields in declaration order, the
equality-key fields, its equality domain and its declared construction constraints. The runtime
creates me when the descriptor is established and answers me from aValueClass valueDescriptor.

I am an immutable-content identity object owned by the runtime metadata domain: reads succeed,
writes fail with ImmutableError. Reflection may inspect me (§1.10) but nothing can mutate the
protected descriptor I describe: changing fields, key, domain or constraints requires a new
concrete class (§28.6)."
Class {
	#name : #ValueDescriptor,
	#superclass : #IdentityObject,
	#instVars : [ 'valueClass', 'fieldNames', 'equalityKey', 'domain', 'constraints' ],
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
	"An Array of Symbols, a subsequence of fieldNames; all fields by default (§1.7.1)."
	^ equalityKey
]

{ #category : #accessing }
ValueDescriptor >> domain [
	^ domain
]

{ #category : #accessing }
ValueDescriptor >> constraints [
	"A Dictionary from field Symbol to constraint Symbol (#number, #integer, #text, #value,
	#identity, ...), or an empty Dictionary."
	^ constraints
]

{ #category : #testing }
ValueDescriptor >> isKeyField: aSymbol [
	^ equalityKey includes: aSymbol
]

{ #category : #printing }
ValueDescriptor >> printOn: aStream [
	aStream nextPutAll: 'ValueDescriptor('; print: valueClass; nextPutAll: ' fields: '; print: fieldNames; nextPutAll: ' key: '; print: equalityKey; nextPut: $)
]
