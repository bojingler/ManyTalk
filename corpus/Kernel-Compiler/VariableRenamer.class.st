"I give the instance variables that a method uses their new names (ADR-021 C.4; spec §28.3, D274): when a
class calls a variable by another name, the sources of the methods that use it have to say so, or none
of them would compile the next time. I replace the name where it means the variable, and nothing else: not
where an argument, a temporary or a block's parameter of the same name hides the variable, and not in
a comment, a String or a Symbol. So the rest of the source, its layout included, stays as it is.

	VariableRenamer rename: 'fee ^ ceiling * 2' names: { { #ceiling. #limit } } ifImpossible: [ :why | ... ]

It is impossible where the new name means something else at a place that uses the variable, or is used for
something else in the method already; the block gets the reason as the end of a sentence about the
method. Several variables change at once, so two may exchange their names.

I know names alone. That the source belongs to a method which uses the variable, and that the result
compiles, is the caller's to ask."
Class {
	#name : #VariableRenamer,
	#superclass : #IdentityObject,
	#instVars : [ 'names', 'places', 'problem' ],
	#category : 'Kernel-Compiler'
}

{ #category : #renaming }
VariableRenamer class >> rename: aSource names: someNames ifImpossible: aBlock [
	"aSource, a method's, with the variables of someNames, each { old. new }, by their new names; or what
	aBlock answers for the reason why that can't be."
	| renamer |
	renamer := self new setNames: someNames.
	renamer visit: (Parser parseMethod: aSource) hiding: #().
	^ renamer problem isNil ifTrue: [ renamer applyTo: aSource ] ifFalse: [ aBlock value: renamer problem ]
]

{ #category : #initialization }
VariableRenamer >> setNames: someNames [
	names := Dictionary new.
	someNames do: [ :each | names at: (each at: 1) asSymbol put: (each at: 2) asSymbol ].
	places := OrderedCollection new.
	problem := nil
]

{ #category : #accessing }
VariableRenamer >> problem [
	"Why the variables can't get their names in this method, or nil."
	^ problem
]

{ #category : #visiting }
VariableRenamer >> visitAll: someNodes hiding: someNames [
	someNodes do: [ :each | self visit: each hiding: someNames ]
]

{ #category : #visiting }
VariableRenamer >> visit: aNodeOrNil hiding: someNames [
	"Note the places in aNodeOrNil that mean a variable, where the arguments and temporaries someNames are visible."
	aNodeOrNil isNil ifTrue: [ ^ self ].
	aNodeOrNil isVariableNode ifTrue: [ ^ self visitName: aNodeOrNil hiding: someNames ].
	aNodeOrNil isMethodNode ifTrue: [ ^ self visit: aNodeOrNil body hiding: (self namesOf: aNodeOrNil arguments) ].
	aNodeOrNil isBlockNode ifTrue: [ ^ self visit: aNodeOrNil body hiding: someNames , (self namesOf: aNodeOrNil arguments) ].
	aNodeOrNil isSequenceNode ifTrue: [
		| visible |
		visible := someNames , (self namesOf: aNodeOrNil temporaries).
		self visitAll: (aNodeOrNil temporaries collect: [ :each | each initialiser ]) hiding: visible.
		^ self visitAll: aNodeOrNil statements hiding: visible ].
	aNodeOrNil isReturnNode ifTrue: [ ^ self visit: aNodeOrNil value hiding: someNames ].
	aNodeOrNil isAssignmentNode ifTrue: [
		self visit: aNodeOrNil variable hiding: someNames.
		^ self visit: aNodeOrNil value hiding: someNames ].
	aNodeOrNil isSendNode ifTrue: [
		self visit: aNodeOrNil receiver hiding: someNames.
		^ self visitAll: aNodeOrNil arguments hiding: someNames ].
	aNodeOrNil isCascadeNode ifTrue: [
		self visit: aNodeOrNil receiver hiding: someNames.
		^ self visitAll: aNodeOrNil messages hiding: someNames ].
	aNodeOrNil isBraceArrayNode ifTrue: [ self visitAll: aNodeOrNil elements hiding: someNames ]
]

{ #category : #visiting }
VariableRenamer >> visitName: aVariableNode hiding: someNames [
	| name new |
	name := aVariableNode name asSymbol.
	(someNames includes: name) ifTrue: [ ^ self ].
	new := names at: name ifAbsent: [
		^ (names includes: name) ifTrue: [ self impossible: 'uses something else that is called `' , name asString , '`' ] ].
	(someNames includes: new) ifTrue: [ ^ self impossible: 'has an argument or a temporary that is called `' , new asString , '`' ].
	places add: { aVariableNode start. aVariableNode end. new }
]

{ #category : #visiting }
VariableRenamer >> impossible: aString [
	problem isNil ifTrue: [ problem := aString ]
]

{ #category : #visiting }
VariableRenamer >> namesOf: someNodes [
	^ (someNodes collect: [ :each | each name asSymbol ]) asArray
]

{ #category : #renaming }
VariableRenamer >> applyTo: aSource [
	"aSource with the new names at the places noted, which are offsets into its bytes."
	| var at |
	at := 0.
	^ [ :builder |
		(places sorted: [ :one :other | (one at: 1) <= (other at: 1) ]) do: [ :each |
			builder nextPutAll: (Scanner textOf: aSource from: at to: (each at: 1)); nextPutAll: (each at: 3) asString.
			at := each at: 2 ].
		builder nextPutAll: (Scanner textOf: aSource from: at to: aSource asByteArray size).
		builder contents ] value: StringBuilder new
]
