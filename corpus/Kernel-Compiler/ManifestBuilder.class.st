"I build the capture manifest of a block the CodeGenerator has compiled (spec §6.8.3, §6.8.8;
ADR-021 B.1), the mirror of what mt_compiler::codegen::Compiler::closure records: from the scope's
captures — every outer slot its code or a nested block uses, as (level, slot) with the capture
kind the slot's kind implies: an immutable binding imported by copy for an argument, an
assign-once or initialised temporary and an inlined parameter, a mutable cell for a var temporary
or, under #classic, any plain temporary (TempDecl captureKind) — the entries { name. kind. level.
index } sorted by (level, index), named after the owning scope's slot (the scope level levels out),
self last when the receiver, an instance variable or super is used; and the home descriptor (the
method's class name and selector, the block's lexical depth, whether a ^ occurs lexically inside),
as a ManifestModel for the BlockModel. The nested dependencies (§6.8.3) are the manifests of the
block's own block literals, which the assembly (B.2) collects from the literal frame; the model
does not repeat them. hasNonLocalReturn is the same flag the BlockModel carries
(contains_lexical_nlr). Pure (ADR-009 P8)."
Class {
	#name : #ManifestBuilder,
	#superclass : #IdentityObject,
	#category : 'Kernel-Compiler'
}

{ #category : #building }
ManifestBuilder class >> manifestFor: aCodeScope enclosing: scopeCollection homeClassName: aClassName homeSelector: aSelector homeDepth: aDepth [
	"The ManifestModel of a block whose scope aCodeScope has been popped from the generator's
	scopes (scopeCollection, the method's first, the block's immediate parent last): the sorted
	captures named by their owning scope's slot, self last, and the home descriptor."
	| entries |
	entries := OrderedCollection new.
	aCodeScope sortedCaptures do: [ :each |
		| level slot owner |
		level := each at: 1.
		slot := each at: 2.
		owner := scopeCollection at: scopeCollection size - level + 1.
		entries add: (ManifestModel entryNamed: (owner temps at: slot + 1) name kind: (each at: 3) level: level index: slot) ].
	aCodeScope usesSelf ifTrue: [ entries add: ManifestModel selfEntry ].
	^ ManifestModel
		entries: entries
		homeClassName: aClassName
		homeSelector: aSelector
		homeDepth: aDepth
		hasNonLocalReturn: aCodeScope hasNlr
]

{ #category : #building }
ManifestBuilder class >> entriesNamed: nameArray kinds: kindArray levels: levelArray indices: indexArray [
	"Entries from parallel Arrays, for tests and hand-built models: sorted by (level, index), a
	#self kind last."
	| entries |
	entries := OrderedCollection new.
	nameArray doWithIndex: [ :name :i |
		entries add: (ManifestModel entryNamed: name kind: (kindArray at: i) level: (levelArray at: i) index: (indexArray at: i)) ].
	^ self sortEntries: entries
]

{ #category : #building }
ManifestBuilder class >> sortEntries: aCollection [
	"Entries sorted as CaptureManifest::entries are: by (level, index, kind), self last."
	^ aCollection asArray sorted: [ :a :b |
		| selfA selfB |
		selfA := (a at: 2) == #self.
		selfB := (b at: 2) == #self.
		selfA = selfB
			ifTrue: [
				(a at: 3) < (b at: 3)
					or: [ (a at: 3) = (b at: 3) and: [ (a at: 4) < (b at: 4) or: [ (a at: 4) = (b at: 4) and: [ (self kindRank: (a at: 2)) <= (self kindRank: (b at: 2)) ] ] ] ] ]
			ifFalse: [ selfB ] ]
]

{ #category : #building }
ManifestBuilder class >> kindRank: aKind [
	"CaptureKind's declaration order: immutable binding, mutable cell, self."
	aKind == #immutableBinding ifTrue: [ ^ 0 ].
	aKind == #mutableCell ifTrue: [ ^ 1 ].
	^ 2
]
