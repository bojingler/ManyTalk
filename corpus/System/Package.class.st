"I am one package of the image as its manifest declares it (ADR-021 C.1; ADR-004: package.st,
one directory per package): name, the packages it requires (its load order), its temporaries
policy (#immutable or #classic, ADR-012 §6), its class-variables policy (#immutable or
#classic, ADR-014 §6) and its comment, or nil. The image builder (mt-boot's lowering, slice
WS-B7.1) creates one of me per manifest in load order and binds them, as a read-only Array, to
Smalltalk packages — SystemDictionary's class variable Packages, sealed with every other
class-side constant by bootstrapSeal —, so that a program, the in-image compiler (the fixpoint
compiles every method under its package's temporaries policy, ADR-021 B.4) and the tools can ask
the image what it was built from. PackageManager (WS-C8.1) copies the records into its registry at
its first turn and adds the packages defined at run time with
name:requires:temporaries:classVariables:comment: (C.6: their policies are #immutable).

I am a value: equal by my fields and reference-free — requires is a read-only Array of Symbols
(the factory keeps a read-only Array and copies any other), the policies Symbols, the comment a
String —, so I cross every boundary as data. As §1.4 has it, the embedded Array contributes its
identity to my equality: two records are = when they share their requires Array (the image's
records each have their own), and the registry compares records by name."
Class {
	#name : #Package,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #name, #requires, #temporaries, #classVariables, #comment ],
	#category : 'System'
}

{ #category : #'instance creation' }
Package class >> name: aSymbol requires: anArray temporaries: temporariesPolicy classVariables: classVariablesPolicy comment: aStringOrNil [
	"A package record with every field given: aSymbol the name, anArray the required package
	names as Symbols (kept as given when read-only, copied read-only otherwise), the policies
	#immutable or #classic, the comment a String or nil."
	^ self basicNew
		setName: aSymbol
		requires: (anArray isReadOnly ifTrue: [ anArray ] ifFalse: [ anArray asReadOnlyCopy ])
		temporaries: temporariesPolicy
		classVariables: classVariablesPolicy
		comment: aStringOrNil;
		complete
]

{ #category : #initialization }
Package >> setName: aSymbol requires: anArray temporaries: temporariesPolicy classVariables: classVariablesPolicy comment: aStringOrNil [
	name := aSymbol.
	requires := anArray.
	temporaries := temporariesPolicy.
	classVariables := classVariablesPolicy.
	comment := aStringOrNil
]

{ #category : #accessing }
Package >> name [
	"The package name, a Symbol: #'Kernel-Objects'."
	^ name
]

{ #category : #accessing }
Package >> requires [
	"The names of the packages loaded before this one (#requires), a read-only Array of Symbols."
	^ requires
]

{ #category : #accessing }
Package >> temporaries [
	"The policy for plain temporaries (ADR-012 §6): #immutable, the default — a plain | x | is an
	assign-once binding — or #classic, every plain temporary a cell."
	^ temporaries
]

{ #category : #accessing }
Package >> classVariables [
	"The policy for class-side variables (ADR-014 §6): #immutable, the default — constants unless
	declared var, local, dynamic or once — or #classic, every one a cell."
	^ classVariables
]

{ #category : #accessing }
Package >> comment [
	"The package comment, or nil."
	^ comment
]

{ #category : #testing }
Package >> isClassic [
	"Whether either policy keeps the classic semantics (unconverted code, ADR-009 Decision 3)."
	^ temporaries == #classic or: [ classVariables == #classic ]
]

{ #category : #printing }
Package >> printOn: aStream [
	aStream nextPutAll: 'Package '; nextPutAll: name
]
