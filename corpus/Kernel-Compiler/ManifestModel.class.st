"I am the capture manifest of a BlockModel (spec §6.8.3, §6.8.8; ADR-021 B.1), the mirror of
mt_bytecode::model::CaptureManifest with its HomeDescriptor: every lexical dependency of the block's
code and of its nested blocks' code, and the non-authorizing description of the home activation.

entries is a read-only Array of entries, each a read-only Array { name. kind. level. index } —
the binding's source name (a Symbol; #self for the receiver), its kind (#immutableBinding: an
argument or a binding imported by copying its value, §6.8.4; #mutableCell: a | var x | temporary,
a logical cell that needs a capture policy at a boundary, §6.8.5; #self: the lexical receiver, also
needed for super sends and instance variables), the scope level (1 = the block's immediately
enclosing scope; 0 for self) and the slot index in that scope (0 for self) — sorted by (level, index,
kind) with self last, as CaptureManifest::entries is. The assembly (B.2) splits them into the heap
manifest's immutableBindings and mutableCells triples { name. level. index }
(mt_core::layout::manifest_entry), sets referencesSelf, and builds nestedDependencies from the
manifests of the block's nested block literals, which this model therefore does not repeat.

homeClassName (Foo or Foo class), homeSelector, homeDepth (1 for a block written directly in the
method) and hasNonLocalReturn are the HomeDescriptor: what identifies the lexical non-local-return
home and decides whether a return is legal, nothing more; the runtime adds the home activation's
identity when the closure is created. A value: a model crosses a callback boundary (B.5)."
Class {
	#name : #ManifestModel,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #entries, #homeClassName, #homeSelector, #homeDepth, #hasNonLocalReturn ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
ManifestModel class >> entries: aCollection homeClassName: aClassName homeSelector: aSelector homeDepth: anInteger hasNonLocalReturn: aBoolean [
	"The manifest with its entries (each made by entryNamed:kind:level:index: or selfEntry; any
	collection, copied read-only) and its home descriptor."
	^ self basicNew
		setEntries: aCollection asArray asReadOnlyCopy
			homeClassName: aClassName
			homeSelector: aSelector
			homeDepth: anInteger
			hasNonLocalReturn: aBoolean;
		complete
]

{ #category : #'instance creation' }
ManifestModel class >> entryNamed: aSymbol kind: aKind level: aLevel index: anIndex [
	"One entry { name. kind. level. index } with kind #immutableBinding or #mutableCell."
	^ (Array with: aSymbol with: aKind with: aLevel with: anIndex) asReadOnlyCopy
]

{ #category : #'instance creation' }
ManifestModel class >> selfEntry [
	"The entry for the receiver (CaptureEntry::self_reference)."
	^ self entryNamed: #self kind: #self level: 0 index: 0
]

{ #category : #constants }
ManifestModel class >> captureKinds [
	^ #(#immutableBinding #mutableCell #self)
]

{ #category : #initialization }
ManifestModel >> setEntries: anArray homeClassName: aClassName homeSelector: aSelector homeDepth: anInteger hasNonLocalReturn: aBoolean [
	entries := anArray.
	homeClassName := aClassName.
	homeSelector := aSelector.
	homeDepth := anInteger.
	hasNonLocalReturn := aBoolean
]

{ #category : #accessing }
ManifestModel >> entries [
	"The entries { name. kind. level. index }, a read-only Array."
	^ entries
]

{ #category : #accessing }
ManifestModel >> homeClassName [
	^ homeClassName
]

{ #category : #accessing }
ManifestModel >> homeSelector [
	^ homeSelector
]

{ #category : #accessing }
ManifestModel >> homeDepth [
	^ homeDepth
]

{ #category : #accessing }
ManifestModel >> hasNonLocalReturn [
	"Whether a ^ occurs lexically in the block or a nested block (§6.9.6)."
	^ hasNonLocalReturn
]

{ #category : #accessing }
ManifestModel >> entriesOfKind: aKind [
	"The entries of one capture kind, in order, as a fresh Array."
	^ entries select: [ :each | (each at: 2) == aKind ]
]

{ #category : #accessing }
ManifestModel >> immutableBindings [
	"The { name. level. index } triples of the imported immutable bindings, as the heap manifest
	holds them (mt_core::layout::manifest_entry)."
	^ (self entriesOfKind: #immutableBinding) collect: [ :each | Array with: (each at: 1) with: (each at: 3) with: (each at: 4) ]
]

{ #category : #accessing }
ManifestModel >> mutableCells [
	"The { name. level. index } triples of the captured mutable cells."
	^ (self entriesOfKind: #mutableCell) collect: [ :each | Array with: (each at: 1) with: (each at: 3) with: (each at: 4) ]
]

{ #category : #accessing }
ManifestModel >> entryAtLevel: aLevel index: anIndex [
	"The entry for an outer temporary, or nil (CaptureManifest::entry)."
	^ entries detect: [ :each | (each at: 2) ~~ #self and: [ (each at: 3) = aLevel and: [ (each at: 4) = anIndex ] ] ] ifNone: [ nil ]
]

{ #category : #testing }
ManifestModel >> referencesSelf [
	"Whether the block needs the receiver (CaptureManifest::references_self)."
	^ entries anySatisfy: [ :each | (each at: 2) == #self ]
]

{ #category : #printing }
ManifestModel >> printOn: aStream [
	"The disassembler's manifest line without its label: name (kind, level l, index i); self, or
	(none)."
	entries isEmpty ifTrue: [ ^ aStream nextPutAll: ' (none)' ].
	entries doWithIndex: [ :each :index |
		index > 1 ifTrue: [ aStream nextPut: $; ].
		(each at: 2) == #self
			ifTrue: [ aStream nextPutAll: ' self' ]
			ifFalse: [
				aStream space; nextPutAll: (each at: 1) asString; nextPutAll: ' ('.
				aStream nextPutAll: ((each at: 2) == #mutableCell ifTrue: [ 'mutable cell' ] ifFalse: [ 'immutable binding' ]).
				aStream nextPutAll: ', level '; print: (each at: 3); nextPutAll: ', index '; print: (each at: 4); nextPut: $) ] ]
]
