"I describe the lexical dependencies of a block (spec §6.8.3), as established by the compiler:
the immutable bindings it imports (arguments, binding-block locals, self when used), the mutable
lexical cells it reads or writes, whether it references self, the non-authorizing descriptor of
its home activation, the dependencies of its nested blocks, and whether a non-local return
occurs lexically. Boundary invocation (§6.8.2) and safe-callable construction (§6.9.3) validate
a capture plan against me; I am descriptive and read-only and grant nothing."
Class {
	#name : #CaptureManifest,
	#superclass : #IdentityObject,
	#instVars : [ 'immutableBindings', 'mutableCells', 'referencesSelf', 'homeDescriptor', 'nestedDependencies', 'hasNonLocalReturn' ],
	#category : 'Kernel-Closures'
}

{ #category : #accessing }
CaptureManifest >> immutableBindings [
	"An Array of Symbols."
	^ immutableBindings
]

{ #category : #accessing }
CaptureManifest >> mutableCells [
	"An Array of Symbols naming the captured assignable temporaries."
	^ mutableCells
]

{ #category : #accessing }
CaptureManifest >> referencesSelf [
	^ referencesSelf
]

{ #category : #accessing }
CaptureManifest >> homeDescriptor [
	"A non-authorizing description of the home activation (method and class), never a Context."
	^ homeDescriptor
]

{ #category : #accessing }
CaptureManifest >> nestedDependencies [
	"The manifests of lexically nested blocks."
	^ nestedDependencies
]

{ #category : #testing }
CaptureManifest >> hasNonLocalReturn [
	^ hasNonLocalReturn
]

{ #category : #testing }
CaptureManifest >> capturesMutableCells [
	^ mutableCells notEmpty
]

{ #category : #testing }
CaptureManifest >> includesBinding: aSymbol [
	^ (immutableBindings includes: aSymbol) or: [ mutableCells includes: aSymbol ]
]

{ #category : #printing }
CaptureManifest >> printOn: aStream [
	aStream nextPutAll: 'CaptureManifest(immutable: '; print: immutableBindings; nextPutAll: ' mutable: '; print: mutableCells; nextPut: $)
]
