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

A package adds a method to a class of another one in a category that names it, *Package or *Package-protocol,
Tonel's convention. The image has nothing else that says to which package a method belongs, so my class
side decides what a category names, for everybody who asks (nameInCategory:known:), as the image builder
does (mt_syntax::tonel::extension_package); and problemOfCategory:... says why a method of a package's
directory stands in a category that does not name it, in the builder's words.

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

{ #category : #testing }
Package class >> isFolderName: aString [
	"Whether the tools write a package of this name, whose folder has it too: the letters A to Z and a to z, digits, - and _ alone, no - in front, as the host's rule for the folders of a sources root has it (mt_net's is_package_name)."
	^ (aString size between: 1 and: 255)
		and: [ aString first ~= $- and: [ aString allSatisfy: [ :each | each codePoint < 128 and: [ each isLetter or: [ each isDigit or: [ each = $- or: [ each = $_ ] ] ] ] ] ] ]
]

{ #category : #testing }
Package class >> wordsOfFolderNames [
	^ 'the letters A to Z and a to z, digits, - and _, and no - in front'
]

{ #category : #'extension categories' }
Package class >> nameInCategory: aCategoryOrNil known: aBlock [
	"The package that an extension category names, *Package or *Package-protocol, a Symbol: the longest name for
	which aBlock, given a String, answers true, so that with Shop and Shop-Core *Shop-Core-accessing names
	Shop-Core, wherever it stands. nil for a category without a star and for one that names no package;
	capitals count. aBlock is asked for the candidates alone, as many as the category has hyphens and one
	more, never for every package there is (slice WS-K46)."
	| text |
	aCategoryOrNil == nil ifTrue: [ ^ nil ].
	text := aCategoryOrNil asString.
	(text notEmpty and: [ text first = $* ]) ifFalse: [ ^ nil ].
	text size to: 2 by: -1 do: [ :end |
		(end = text size or: [ (text at: end + 1) = $- ]) ifTrue: [
			| candidate |
			candidate := text copyFrom: 2 to: end.
			(aBlock value: candidate) ifTrue: [ ^ candidate asSymbol ] ] ].
	^ nil
]

{ #category : #'extension categories' }
Package class >> problemOfCategory: aCategoryOrNil ofMethod: aMethodName in: aPackageName onClassOf: anOwnerName known: aBlock [
	"Why aCategoryOrNil does not say that the method aMethodName ('Object >> orderUp'), which stands in the directory of the package aPackageName and is on a class of anOwnerName, belongs to aPackageName, with the category to write; nil where it says so. The words of the image builder (mt_boot's category_problem), which refuses the same."
	| category package star named longest says var write |
	category := (aCategoryOrNil ifNil: [ '' ]) asString.
	package := aPackageName asString.
	star := category beginsWith: '*'.
	named := (self nameInCategory: category known: aBlock) ifNotNil: [ :name | name asString ].
	(named = package or: [ star not and: [ package = anOwnerName asString ] ]) ifTrue: [ ^ nil ].
	longest := named notNil and: [ named size > package size and: [ named beginsWith: package ] ].
	says := named
		ifNotNil: [ '`' , category , '` names ' , named , (longest ifTrue: [ ', the longest name of a package that is there' ] ifFalse: [ '' ]) ]
		ifNil: [
			category isEmpty
				ifTrue: [ 'it has none' ]
				ifFalse: [ '`' , category , (star ifTrue: [ '` names no package (capitals count)' ] ifFalse: [ '` names none' ]) ] ].
	package = anOwnerName asString ifTrue: [
		write := star ifTrue: [ self protocolIn: category after: (named ifNil: [ package ]) ] ifFalse: [ category ].
		^ aMethodName , ': ' , (aMethodName copyFrom: 1 to: (aMethodName indexOf: $ ) - 1) , ' is a class of ' , package , ' itself, and '
			, says , '. Write ' , (write isEmpty ifTrue: [ 'a protocol without a star' ] ifFalse: [ '#''' , write , '''' ]) ].
	^ aMethodName , ': ' , package , ' adds this method to a class of ' , anOwnerName asString , ', so its category has to name ' , package , ', and ' , says
		, '. Write { #category : #''' , (self categoryOf: package insteadOf: category known: aBlock) , ''' }'
		, (longest ifTrue: [ ', or move the method into the folder of ' , named , ' if it is that one''s' ] ifFalse: [ '' ])
]

{ #category : #'extension categories' }
Package class >> categoryOf: aPackageName insteadOf: aCategory known: aBlock [
	"The category with the star of aPackageName to write for a method that stands in aCategory: with the protocol that aCategory says beside a package, where *Package-protocol then still names aPackageName, and else *Package alone."
	| protocol write |
	protocol := (aCategory beginsWith: '*')
		ifTrue: [ self protocolIn: aCategory after: ((self nameInCategory: aCategory known: aBlock) ifNil: [ aPackageName ] ifNotNil: [ :named | named asString ]) ]
		ifFalse: [ aCategory ].
	write := '*' , aPackageName , '-' , protocol.
	^ (protocol isEmpty or: [ (self nameInCategory: write known: aBlock) asString ~= aPackageName ]) ifTrue: [ '*' , aPackageName ] ifFalse: [ write ]
]

{ #category : #'extension categories' }
Package class >> protocolIn: aCategory after: aPackageName [
	"What aCategory says behind its star and aPackageName, whatever its capitals, without the hyphens between: 'accessing' of *Shop-accessing after Shop; empty where it does not begin so."
	| rest var start |
	rest := aCategory copyFrom: 2 to: aCategory size.
	rest size > aPackageName size ifFalse: [ ^ '' ].
	start := aPackageName size + 1.
	(((rest copyFrom: 1 to: aPackageName size) sameAs: aPackageName) and: [ (rest at: start) = $- ]) ifFalse: [ ^ '' ].
	[ start <= rest size and: [ (rest at: start) = $- ] ] whileTrue: [ start := start + 1 ].
	^ rest copyFrom: start to: rest size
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
