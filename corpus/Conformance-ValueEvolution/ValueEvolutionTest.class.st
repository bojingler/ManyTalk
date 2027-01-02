"Conformance tests for interactive value evolution (spec §28.6; rows F-34.3-119 to F-34.3-123,
F-34.3-125, F-34.3-126). A new version of ConformanceVersioned is declared at run time with
ValueClass named:fields:equalityKey:, the explicit new-version route of §28.6.2; the tests show
that nothing else can change a descriptor, that existing values keep their class, domain,
representation and hash, that rebinding the class name rewrites no value, and that migration is
ordinary application computation: it constructs replacements through the new descriptor's
completion, installs them with ordinary stores, may stop half way, and must handle key
collisions and changed domains itself. Tests that rebind the global restore it in an ensure:
block. Stage 5 adds F-34.3-124: the same migration inside Transaction atomic: is all or nothing
(ADR-019 C.8), written by WS-D5 in round 1 and running since WS-T1.2 with WS-T2.1. M7 adds
F-34.3-186's layout-change leg over the one writer's new-version workflow (ADR-021 C.5, I; slice
WS-D7.2): an equality revision of a value class defined through PackageManager, applied as a new
version, rebinds the name to a class with a fresh descriptor and domain while the old values keep
their class, descriptor, domain and hash; it skips, naming WS-C8.2, while the manager answers
unavailable for class definitions."
Class {
	#name : #ValueEvolutionTest,
	#superclass : #TestCase,
	#category : 'Conformance-ValueEvolution'
}

{ #category : #tests }
ValueEvolutionTest >> testDescriptorChangingEditsRejectedOrRoutedToNewVersion [
	<conforms: 'F-34.3-119'>
	| descriptor existing replacement |
	descriptor := ConformanceVersioned valueDescriptor.
	existing := ConformanceVersioned a: 1 b: 2.
	"Editing the established descriptor in place is rejected without effect (§28.6.1, §1.10)."
	self should: [ descriptor instVarAt: 2 put: #(a b c) ] raise: ProtectedObjectError.
	self should: [ descriptor fieldNames at: 1 put: #z ] raise: ImmutableError.
	self should: [ descriptor equalityKey at: 2 put: #a ] raise: ImmutableError.
	self assert: ConformanceVersioned valueDescriptor == descriptor.
	self assert: descriptor fieldNames = #(a b) asArray.
	self assert: descriptor equalityKeyNames = #(a b) asArray.
	"An invalid new-version declaration establishes nothing and leaves no partial change."
	self should: [ ValueClass named: #ConformanceVersioned fields: #(a a c) equalityKey: #(a) ] raise: InvalidDeclaration.
	self should: [ ValueClass named: #ConformanceVersioned fields: #(a b) equalityKey: #(c) ] raise: InvalidDeclaration.
	self assert: (Smalltalk at: #ConformanceVersioned) == ConformanceVersioned.
	self assert: ConformanceVersioned valueDescriptor == descriptor.
	"The explicit route: a fresh concrete class with its own descriptor and domain (§28.6.2),
	answered without being bound; the existing class and its values are untouched."
	replacement := self declareNextVersion.
	self deny: replacement == ConformanceVersioned.
	self deny: replacement valueDescriptor == descriptor.
	self deny: replacement valueDescriptor domain == descriptor domain.
	self assert: replacement valueDescriptor fieldNames = #(a b c) asArray.
	self assert: (Smalltalk at: #ConformanceVersioned) == ConformanceVersioned.
	self assert: existing class == ConformanceVersioned.
	self assert: ConformanceVersioned valueDescriptor == descriptor.
	self assert: existing = (ConformanceVersioned a: 1 b: 2)
]

{ #category : #tests }
ValueEvolutionTest >> testOldValuesRetainClassDomainRepresentationAndHash [
	<conforms: 'F-34.3-120'>
	| old hashBefore descriptor domain newVersion newValue |
	old := ConformanceVersioned a: 1 b: 'one'.
	hashBefore := old hash.
	descriptor := old class valueDescriptor.
	domain := descriptor domain.
	newVersion := self declareNextVersion.
	newValue := newVersion fromFields: #(1 'one' nil).
	self assert: old class == ConformanceVersioned.
	self assert: old class valueDescriptor == descriptor.
	self assert: old class valueDescriptor domain == domain.
	self assert: old hash = hashBefore.
	self assert: old identityHash = hashBefore.
	"The representation is the declared one: two fields, no third slot."
	self assert: (old instVarAt: 1) = 1.
	self assert: (old instVarAt: 2) = 'one'.
	self should: [ old instVarAt: 3 ] raise: SubscriptOutOfBounds.
	self assert: old a = 1.
	self assert: old = (ConformanceVersioned a: 1 b: 'one').
	self assert: old hash = (ConformanceVersioned a: 1 b: 'one') hash.
	"Values of the two versions live in distinct nominal domains (§28.6.5)."
	self deny: old = newValue.
	self deny: newValue = old.
	self assert: newValue class == newVersion.
	self assert: (newValue instVarAt: 1) = 1.
	self assert: (newValue instVarAt: 3) isNil
]

{ #category : #tests }
ValueEvolutionTest >> testClassNameRebindingDoesNotRewriteExistingValues [
	<conforms: 'F-34.3-121'>
	| original old newVersion |
	original := ConformanceVersioned.
	old := ConformanceVersioned a: 7 b: 8.
	newVersion := self declareNextVersion.
	[ Smalltalk at: #ConformanceVersioned put: newVersion.
	  self assert: (Smalltalk at: #ConformanceVersioned) == newVersion.
	  "Rebinding is a binding modification (§1.10, §28.6.2): code compiled from now on sees
	  the new class, existing values keep their class, descriptor and hash."
	  self assert: (Compiler evaluate: 'ConformanceVersioned') == newVersion.
	  self assert: (Compiler evaluate: 'ConformanceVersioned fromFields: #(7 8 nil)') class == newVersion.
	  self assert: old class == original.
	  self deny: old class == (Smalltalk at: #ConformanceVersioned).
	  self assert: old class valueDescriptor fieldNames = #(a b) asArray.
	  self assert: (old instVarAt: 1) = 7.
	  self assert: old = (original a: 7 b: 8).
	  self deny: old = (newVersion fromFields: #(7 8 nil)) ]
		ensure: [ Smalltalk at: #ConformanceVersioned put: original ].
	self assert: (Smalltalk at: #ConformanceVersioned) == original.
	self assert: old class == original.
	self assert: old = (ConformanceVersioned a: 7 b: 8)
]

{ #category : #tests }
ValueEvolutionTest >> testMigrationPreservesEnclosingIdentityObjects [
	<conforms: 'F-34.3-122'>
	| account accounts identityHashBefore oldBalance newVersion newBalance |
	account := ConformanceAccount holder: 'ada' balance: (ConformanceVersioned a: 100 b: 'CHF').
	accounts := IdentitySet with: account.
	identityHashBefore := account identityHash.
	oldBalance := account balance.
	newVersion := self declareNextVersion.
	"Construct the replacement through the new descriptor's completion (§28.6.3), then
	install it with an ordinary store into the record (§28.6.4)."
	newBalance := newVersion fromFields: { oldBalance a. oldBalance b. #migrated }.
	account balance: newBalance.
	self assert: account identityHash = identityHashBefore.
	self assert: (accounts includes: account).
	self assert: account holder = 'ada'.
	self assert: account balance == newBalance.
	self assert: account balance class == newVersion.
	"Migration constructs; it never modifies the old value (§28.6.3)."
	self assert: oldBalance class == ConformanceVersioned.
	self assert: oldBalance a = 100.
	self deny: oldBalance = newBalance.
	self should: [ oldBalance instVarAt: 1 put: 200 ] raise: ImmutableError.
	self assert: (oldBalance instVarAt: 1) = 100
]

{ #category : #tests }
ValueEvolutionTest >> testOrdinaryMigrationFailureAllowsPartialProgress [
	<conforms: 'F-34.3-123'>
	| constraints strict accounts migrated |
	constraints := Dictionary new.
	constraints at: #a put: #integer.
	strict := ValueClass named: #ConformanceVersionedStrict fields: #(a b) equalityKey: #(a b) constraints: constraints.
	accounts := Array
		with: (ConformanceAccount holder: 'first' balance: (ConformanceVersioned a: 1 b: 'ok'))
		with: (ConformanceAccount holder: 'second' balance: (ConformanceVersioned a: 2 b: 'ok'))
		with: (ConformanceAccount holder: 'third' balance: (ConformanceVersioned a: 'three' b: 'not an integer'))
		with: (ConformanceAccount holder: 'fourth' balance: (ConformanceVersioned a: 4 b: 'ok')).
	migrated := OrderedCollection new.
	"The third replacement violates the new descriptor's constraint: completion fails, the
	loop stops, and nothing is rolled back (§28.6.3, §28.6.4)."
	self should: [
		accounts do: [ :each |
			each balance: (strict fromFields: { each balance a. each balance b }).
			migrated add: each holder ] ]
		raise: ValueConstructionError.
	self assert: migrated asArray = #('first' 'second') asArray.
	self assert: (accounts at: 1) balance class == strict.
	self assert: (accounts at: 2) balance class == strict.
	self assert: (accounts at: 3) balance class == ConformanceVersioned.
	self assert: (accounts at: 4) balance class == ConformanceVersioned.
	self assert: (accounts at: 3) balance a = 'three'.
	self assert: ((accounts at: 1) balance instVarAt: 1) = 1.
	"Continuing past the failure is ordinary application control flow."
	(accounts at: 4) balance: (strict fromFields: #(4 'ok')).
	self assert: (accounts at: 4) balance class == strict.
	self assert: (accounts at: 3) balance class == ConformanceVersioned
]

{ #category : #tests }
ValueEvolutionTest >> testContainerMigrationHandlesKeyCollisionsAndChangedDomains [
	<conforms: 'F-34.3-125'>
	| old keyOnly migrated collisions |
	old := Dictionary new.
	old at: (ConformanceVersioned a: 1 b: 'x') put: 10.
	old at: (ConformanceVersioned a: 1 b: 'y') put: 20.
	old at: (ConformanceVersioned a: 2 b: 'x') put: 30.
	"The new version drops b: two old keys map to one new key, and the migration decides what
	a collision means (§28.6.5); here the values are added up."
	keyOnly := ValueClass named: #ConformanceVersioned fields: #(a) equalityKey: #(a).
	migrated := Dictionary new.
	collisions := OrderedCollection new.
	old keysAndValuesDo: [ :key :value |
		| newKey |
		newKey := keyOnly fromFields: { key a }.
		(migrated includesKey: newKey)
			ifTrue: [
				collisions add: key.
				migrated at: newKey put: (migrated at: newKey) + value ]
			ifFalse: [ migrated at: newKey put: value ] ].
	self assert: migrated size = 2.
	self assert: collisions size = 1.
	self assert: collisions first a = 1.
	self assert: (migrated at: (keyOnly fromFields: #(1))) = 30.
	self assert: (migrated at: (keyOnly fromFields: #(2))) = 30.
	"Changed domain: an old key equals no new key, so it finds nothing in the migrated
	container; the old container is untouched."
	self deny: (keyOnly fromFields: #(1)) = (ConformanceVersioned a: 1 b: 'x').
	self deny: (migrated includesKey: (ConformanceVersioned a: 1 b: 'x')).
	self deny: (old includesKey: (keyOnly fromFields: #(1))).
	self assert: old size = 3.
	self assert: (old at: (ConformanceVersioned a: 1 b: 'x')) = 10.
	self assert: (old at: (ConformanceVersioned a: 1 b: 'y')) = 20.
	self assert: (old at: (ConformanceVersioned a: 2 b: 'x')) = 30.
	"A migration that requires distinct keys detects the duplicate instead of overwriting."
	self should: [
		| strict |
		strict := Dictionary new.
		old keysDo: [ :key |
			| newKey |
			newKey := keyOnly fromFields: { key a }.
			(strict includesKey: newKey) ifTrue: [ self error: 'two keys collide after migration' ].
			strict at: newKey put: key ] ]
		raise: Error
]

{ #category : #tests }
ValueEvolutionTest >> testOldDescriptorsRemainAvailableForReflectionAndReconstruction [
	<conforms: 'F-34.3-126'>
	| original old descriptor newVersion var rebuilt |
	original := ConformanceVersioned.
	old := ConformanceVersioned a: 3 b: 4.
	descriptor := old class valueDescriptor.
	newVersion := self declareNextVersion.
	[ Smalltalk at: #ConformanceVersioned put: newVersion.
	  "Rebinding the name does not make the old descriptor unavailable (§28.6.6): reflection
	  on an old value reaches it and tells it apart from the new one."
	  self assert: old class valueDescriptor == descriptor.
	  self assert: descriptor valueClass == original.
	  self assert: descriptor fieldNames = #(a b) asArray.
	  self assert: descriptor equalityKeyNames = #(a b) asArray.
	  self assert: (descriptor isKeyField: #b).
	  self deny: descriptor == newVersion valueDescriptor.
	  self deny: descriptor domain == newVersion valueDescriptor domain.
	  self deny: descriptor valueClass == (Smalltalk at: #ConformanceVersioned).
	  "Reconstruction through the retained class still completes under the old descriptor."
	  rebuilt := original fromFields: #(3 4).
	  self assert: rebuilt class == original.
	  self assert: rebuilt = old.
	  self assert: rebuilt hash = old hash.
	  self assert: (original a: 3 b: 4) = old.
	  self deny: (newVersion fromFields: #(3 4 nil)) = old ]
		ensure: [ Smalltalk at: #ConformanceVersioned put: original ].
	self assert: old class valueDescriptor == descriptor
]

{ #category : #tests }
ValueEvolutionTest >> testTransactionalReplacementRollsBackManagedState [
	<conforms: 'F-34.3-124'>
	| newVersion owned shared failed |
	"§34.3 'transactional replacement rolling back managed-state changes' (§28.6.4: 'A migration
	requiring all-or-none managed-state replacement must use an applicable transaction';
	§16.2; ADR-019 C.8): a new version of ConformanceVersioned is declared outside the transaction
	— descriptor creation is code modification, refused inside one (§28.6.4, F-34.3-187). Inside
	Transaction atomic: a migration replaces every value of an owned Dictionary and of a
	SharedDictionary with a value of the new version and then fails: every replacement is undone,
	both containers hold the old values, and those keep their class. The same migration in a
	transaction that commits replaces them all."
	newVersion := self declareNextVersion.
	owned := Dictionary new.
	shared := SharedDictionary new: 4.
	#(#x #y #z) doWithIndex: [ :key :i |
		owned at: key put: (ConformanceVersioned a: i b: key).
		shared at: key put: (ConformanceVersioned a: i b: key) ].
	failed := [ Transaction atomic: [
			self migrate: owned and: shared to: newVersion.
			Error signal: 'the migration fails after its replacements' ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: 'the migration fails after its replacements' equals: failed.
	self assert: (owned values allSatisfy: [ :each | each class == ConformanceVersioned ]).
	self assert: (shared values allSatisfy: [ :each | each class == ConformanceVersioned ]).
	self assert: (ConformanceVersioned a: 1 b: #x) equals: (owned at: #x).
	self assert: (ConformanceVersioned a: 3 b: #z) equals: (shared at: #z).
	Transaction atomic: [ self migrate: owned and: shared to: newVersion ].
	self assert: (owned values allSatisfy: [ :each | each class == newVersion ]).
	self assert: (shared values allSatisfy: [ :each | each class == newVersion ]).
	self assert: 3 equals: owned size.
	self assert: 3 equals: shared size
]

{ #category : #tests }
ValueEvolutionTest >> testAnEqualityRevisionThroughThePackageManagerIsANewVersion [
	<conforms: 'F-34.3-186'>
	| name defined |
	"§34.3 'schema-changing edits being rejected or routed to a new class and descriptor' (§28.6.2,
	§28.6.5–28.6.7, §1.10; ADR-011 F.2's layout-change leg, ADR-021 C.5, I), the new-version
	workflow of the one writer for an equality revision: a value class defined with PackageManager
	apply: of a ClassSave with the fields a and b, both in its key, and a new version (newVersion:
	true) whose #equalityKey is a alone. The name is rebound to a new class with a fresh descriptor
	in a fresh nominal domain, where values equal by a are equal; the old values keep their class,
	descriptor, domain and hash, are equal only by both fields as before, and equal no value of the
	new version (§28.6.7: an incompatible equality revision is a new domain). Nothing migrates them
	(§28.6.2 step 5). The class is removed through the manager afterwards; every run defines a fresh
	name. Skips, naming WS-C8.2, while the manager answers unavailable for class definitions."
	name := ('Conformance186Revision' , (Array new: 1) identityHash printString) asSymbol.
	defined := PackageManager
		apply: (self saveOf: name key: #(#a #b) newVersion: false)
		ifRefused: [ :answer | answer ].
	(defined isRefusal and: [ defined tag == #unavailable ]) ifTrue: [
		^ self skip: 'the layout-change leg runs over PackageManager''s class definition and new versions: needs WS-C8.2 (ADR-021 C.3-C.5)' ].
	[ | oldClass old twin descriptor domain hash newClass revised |
	  self deny: defined isRefusal.
	  oldClass := Smalltalk at: name.
	  old := oldClass fromFields: #(1 2).
	  twin := oldClass fromFields: #(1 3).
	  descriptor := oldClass valueDescriptor.
	  domain := descriptor domain.
	  hash := old hash.
	  self deny: old = twin.
	  PackageManager apply: (self saveOf: name key: #(#a) newVersion: true).
	  newClass := Smalltalk at: name.
	  self deny: newClass == oldClass.
	  self deny: newClass valueDescriptor == descriptor.
	  self deny: newClass valueDescriptor domain == domain.
	  self assert: #(#a) asArray equals: newClass valueDescriptor equalityKeyNames asArray.
	  revised := newClass fromFields: #(1 2).
	  self assert: revised = (newClass fromFields: #(1 3)).
	  self assert: revised hash equals: (newClass fromFields: #(1 3)) hash.
	  self assert: old class == oldClass.
	  self assert: oldClass valueDescriptor == descriptor.
	  self assert: descriptor domain == domain.
	  self assert: #(#a #b) asArray equals: descriptor equalityKeyNames asArray.
	  self assert: hash equals: old hash.
	  self deny: old = twin.
	  self deny: old = revised.
	  self deny: revised = old.
	  self assert: old = (oldClass fromFields: #(1 2)) ]
		ensure: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :answer | answer ] ]
]

{ #category : #fixtures }
ValueEvolutionTest >> saveOf: aName key: keyNames newVersion: aBoolean [
	"F-34.3-186's change through the one writer (ADR-021 C.3, C.5): a value class of this package
	named aName with the fields a and b and the equality key given, as the Tonel header the browser
	sends."
	^ ClassSave
		package: #'Conformance-ValueEvolution'
		definition: 'Class {
	#name : #' , aName , ',
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #a, #b ],
	#equalityKey : [ ' , (keyNames inject: '' into: [ :text :each | text isEmpty ifTrue: [ '#' , each ] ifFalse: [ text , ', #' , each ] ]) , ' ],
	#category : ''Conformance-ValueEvolution''
}'
		comment: 'F-34.3-186''s layout-change leg (ValueEvolutionTest)'
		newVersion: aBoolean
		methods: #()
]

{ #category : #fixtures }
ValueEvolutionTest >> migrate: anOwnedDictionary and: aSharedDictionary to: aValueClass [
	"F-34.3-124's migration: replace every value of both containers with a value of aValueClass
	built from the old one's fields (§28.6.3), installed with ordinary stores (§28.6.4)."
	anOwnedDictionary keys do: [ :key |
		| old |
		old := anOwnedDictionary at: key.
		anOwnedDictionary at: key put: (aValueClass fromFields: { old a. old b. #migrated }) ].
	aSharedDictionary keys do: [ :key |
		| old |
		old := aSharedDictionary at: key.
		aSharedDictionary at: key put: (aValueClass fromFields: { old a. old b. #migrated }) ]
]

{ #category : #fixtures }
ValueEvolutionTest >> declareNextVersion [
	"A new concrete class under the same name with the additional field c (§28.6.2); it is
	answered, not bound, and has its own descriptor and nominal domain."
	^ ValueClass named: #ConformanceVersioned fields: #(a b c) equalityKey: #(a b c)
]
