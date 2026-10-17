"I describe the lexical dependencies of a block (spec §6.8.3), as established by the compiler:
the immutable bindings it imports (arguments, binding-block locals, the assign-once temporaries
`| x |` and initialised temporaries `| x := expr |` of ADR-012, self when used), the mutable lexical
cells it reads or writes (`| var x |` temporaries, and every plain temporary of a package under
`#temporaries : #classic`), whether it references self, the non-authorizing descriptor of its
home activation, the dependencies of its nested blocks, and whether a non-local return occurs
lexically. A capture plan names the cells to snapshot; naming an immutable binding is accepted
and redundant (manytalk lint reports it). Boundary invocation (§6.8.2) and safe-callable construction (§6.9.3) validate
a capture plan against me; I am descriptive and read-only and grant nothing. Each binding entry
is a read-only Array { name. scope level. slot index } (mt_core::layout::manifest_entry);
immutableBindingNames, mutableCellNames and allBindingNames (nested blocks included, each name
once) answer the names, which is what Context >> tempNames reports inside a boundary-invoked
child (§28.1, F-34.3-041)."
Class {
	#name : #CaptureManifest,
	#superclass : #IdentityObject,
	#instVars : [ 'immutableBindings', 'mutableCells', 'referencesSelf', 'homeDescriptor', 'nestedDependencies', 'hasNonLocalReturn' ],
	#category : 'Kernel-Closures'
}

{ #category : #accessing }
CaptureManifest >> immutableBindings [
	"The imported immutable bindings as a read-only Array of entries, each a read-only Array
	{ name Symbol. scope level Integer (1 = the defining context). slot index Integer }
	(mt_core::layout::manifest_entry). immutableBindingNames answers the names alone."
	^ immutableBindings
]

{ #category : #accessing }
CaptureManifest >> mutableCells [
	"The captured mutable cells (var temporaries, ADR-012) as a read-only Array of entries, each
	a read-only Array { name Symbol. scope level Integer. slot index Integer }
	(mt_core::layout::manifest_entry). mutableCellNames answers the names alone."
	^ mutableCells
]

{ #category : #accessing }
CaptureManifest >> immutableBindingNames [
	"The names of the imported immutable bindings, as a fresh Array of Symbols. Pure."
	^ immutableBindings collect: [ :each | each at: 1 ]
]

{ #category : #accessing }
CaptureManifest >> mutableCellNames [
	"The names of the captured mutable cells, as a fresh Array of Symbols. Pure."
	^ mutableCells collect: [ :each | each at: 1 ]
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
	"Whether the block itself (nested blocks aside) imports a binding named aSymbol."
	^ (immutableBindings anySatisfy: [ :each | (each at: 1) == aSymbol ])
		or: [ mutableCells anySatisfy: [ :each | (each at: 1) == aSymbol ] ]
]

{ #category : #accessing }
CaptureManifest >> allBindingNames [
	"The names of every binding the block imports from its lexical environment — its own
	immutable bindings and mutable cells first, then those its nested blocks add (§6.8.3) — each
	once, as a fresh Array of Symbols. These are exactly the bindings a boundary invocation
	establishes in the child's environment (ADR-011 D.1), which Context >> tempNames answers
	(§28.1). Pure."
	| names |
	names := OrderedCollection new.
	self addBindingNamesTo: names.
	^ names asArray
]

{ #category : #private }
CaptureManifest >> addBindingNamesTo: anOrderedCollection [
	self immutableBindingNames do: [ :each | (anOrderedCollection includes: each) ifFalse: [ anOrderedCollection add: each ] ].
	self mutableCellNames do: [ :each | (anOrderedCollection includes: each) ifFalse: [ anOrderedCollection add: each ] ].
	nestedDependencies do: [ :each | each addBindingNamesTo: anOrderedCollection ]
]

{ #category : #printing }
CaptureManifest >> printOn: aStream [
	aStream nextPutAll: 'CaptureManifest(immutable: '; print: immutableBindings; nextPutAll: ' mutable: '; print: mutableCells; nextPut: $)
]
