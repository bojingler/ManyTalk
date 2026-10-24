"The package records the image carries (ADR-021 C.1; slice WS-B7.1): Smalltalk packages is a
read-only Array of Package values, one per manifest of the corpus in load order, bound by the
image builder and sealed by the boot phase (ADR-014) — a sealed constant like every class-side
binding, read without instrumentation. The records name every package, its requirements, its
policies and its comment; they are values, so they cross boundaries as data."
Class {
	#name : #PackageTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
PackageTest >> testSmalltalkPackagesListsTheManifests [
	"ADR-021 C.1: one record per manifest, in load order — a package follows what it requires —,
	with the policies of ADR-012 §6 and ADR-014 §6 (every corpus package #immutable) and the
	package comment."
	| packages names |
	packages := Smalltalk packages.
	names := packages collect: [ :each | each name ].
	#(#'Kernel-Objects' #System #SUnit #'Kernel-Tests') do: [ :name |
		self assert: (names includes: name) description: name asString, ' is not listed' ].
	self assert: packages size > 30.
	packages do: [ :each |
		self assert: each isValue.
		self assert: (each temporaries == #immutable or: [ each temporaries == #classic ]).
		self assert: (each classVariables == #immutable or: [ each classVariables == #classic ]).
		each requires do: [ :required |
			self
				assert: (names indexOf: required) < (names indexOf: each name)
				description: required asString, ' is required by ', each name asString, ' but loaded after it' ] ].
	self assert: (packages allSatisfy: [ :each | each isClassic not ]).
	self assert: ((Smalltalk packageNamed: #'Kernel-Tests') requires includes: #SUnit).
	self assert: (Smalltalk packageNamed: #System) comment notNil.
	self assert: (Smalltalk packageNamed: #System) printString equals: 'Package System'.
	self assert: (Smalltalk packageNamed: #Nope ifAbsent: [ #none ]) equals: #none.
	self should: [ Smalltalk packageNamed: #Nope ] raise: KeyNotFound
]

{ #category : #tests }
PackageTest >> testThePackagesAreASealedReadOnlyArrayOfValues [
	"ADR-021 C.1, ADR-014 §1: the Array is read-only and the binding holding it is sealed with
	SystemDictionary's class side; a record is a value equal by its fields (its requires Array by
	identity, §1.4), and the Array of records crosses a boundary as shared data."
	| system twin |
	self assert: (RuntimeDiagnostics isSealed: SystemDictionary).
	self assert: Smalltalk packages isReadOnly.
	self should: [ Smalltalk packages at: 1 put: nil ] raise: ImmutableError.
	self should: [ Compiler evaluate: 'Packages := nil' for: Smalltalk ] raise: ImmutableError.
	system := Smalltalk packageNamed: #System.
	self assert: system requires isReadOnly.
	twin := Package
		name: #System
		requires: system requires
		temporaries: #immutable
		classVariables: #immutable
		comment: system comment.
	self assert: twin equals: system.
	self assert: twin hash equals: system hash.
	self deny: (Package name: #System requires: system requires temporaries: #classic classVariables: #immutable comment: nil) = system.
	self deny: (Package name: #System requires: #() temporaries: #immutable classVariables: #immutable comment: system comment) = system.
	self assert: (Package name: #Fresh requires: #(#System) temporaries: #immutable classVariables: #classic comment: nil) isClassic.
	self assert: [ Smalltalk packages size ] future value equals: Smalltalk packages size.
	self assert: ([ (Smalltalk packageNamed: #System) requires ] future value includes: #'Kernel-Exceptions')
]
