"The lookups and walks of Smalltalk that slice WS-K76 made independent of the image's size (the
size audit's F7, F17), each against the form it replaced, whatever the image's size: the globals
table sorted by name, its first and last keys and names that sort before, between and after
them found or not found by the binary search, at:ifAbsent: one lookup with the semantics of the
two it replaced, a key bound at run time inserted at its sorted place; boundClasses the walk of
Smalltalk keys with a lookup a key; allClasses the sorted walk of the hierarchy and
linkedClassNamed: its detect:, also inside a transaction, and both again after every change that
moves what they answer — a class declared, bound, versioned, removed, a global rebound to another
class, a rename refused —, so that the runtime's list, kept per code-modification epoch and
class-table length, is never stale. Every class a test defines has a fresh name (an identity hash
in it), so a soak defines new classes at every seed."
Class {
	#name : #SystemDictionaryTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
SystemDictionaryTest >> freshName: aString [
	"A class or global name no run has used: the prefix with the identity hash of a fresh object."
	^ (aString , (Array new: 1) identityHash printString , 'x') asSymbol
]

{ #category : #support }
SystemDictionaryTest >> defineClassNamed: aSymbol [
	"An identity class defined at run time, sealed, not bound (Behavior primDefine:)."
	| class |
	class := Behavior primDefine: {
		#name -> aSymbol.
		#superclass -> #IdentityObject.
		#category -> #'Kernel-Tests'.
		#package -> #'Kernel-Tests' }.
	class privateSealDefined.
	^ class
]

{ #category : #support }
SystemDictionaryTest >> walkedBoundClasses [
	"The walk boundClasses replaced: every key whose value is a class of that name."
	| classes absent |
	classes := OrderedCollection new.
	absent := [ nil ].
	Smalltalk keys do: [ :key |
		| value |
		value := Smalltalk at: key ifAbsent: absent.
		(value ~~ nil and: [ (Behavior isClass: value) and: [ (Behavior nameOf: value) == key ] ]) ifTrue: [ classes add: value ] ].
	^ classes asArray
]

{ #category : #support }
SystemDictionaryTest >> sortedWalk [
	"The sort allClasses replaced."
	^ ((Behavior withAllSubclassesOf: Object) sorted: [ :a :b | (Behavior nameOf: a) <= (Behavior nameOf: b) ]) asArray
]

{ #category : #support }
SystemDictionaryTest >> walkedClassNamed: aSymbol [
	"The detect: linkedClassNamed: replaced."
	^ (Behavior allSubclassesOf: Object) detect: [ :each | (Behavior nameOf: each) == aSymbol ] ifNone: [ nil ]
]

{ #category : #support }
SystemDictionaryTest >> assert: anArray isIdenticalTo: anotherArray [
	self assert: anArray size equals: anotherArray size.
	1 to: anArray size do: [ :index | self assert: (anArray at: index) == (anotherArray at: index) ]
]

{ #category : #support }
SystemDictionaryTest >> assertTheClassListsAreTheWalks: someNames [
	"allClasses is the sorted walk, and linkedClassNamed: and classNamed: answer what the walk
	finds for each of someNames."
	self assert: Smalltalk allClasses isIdenticalTo: self sortedWalk.
	someNames do: [ :each |
		| walked bound |
		walked := self walkedClassNamed: each.
		self assert: (Smalltalk linkedClassNamed: each) == walked.
		bound := Smalltalk at: each ifAbsent: [ nil ].
		self assert: (Smalltalk classNamed: each) == ((bound ~~ nil and: [ Behavior isClass: bound ]) ifTrue: [ bound ] ifFalse: [ walked ]) ]
]

{ #category : #tests }
SystemDictionaryTest >> testTheKeysAreSortedByName [
	"The table's order, which the binary search relies on: by name, code point by code point, each
	key once."
	| keys |
	keys := Smalltalk keys.
	self assert: keys size > 100.
	1 to: keys size - 1 do: [ :index | self assert: ((keys at: index) compare: (keys at: index + 1)) < 0 ]
]

{ #category : #tests }
SystemDictionaryTest >> testTheFirstAndLastKeysAndTheNamesAroundThemAreLookedUp [
	"Every key is found, the first and the last among them; a name that sorts before the first
	(#+), after the last (#yourself) or between two keys (#'Object class', right after #Object) is
	no global."
	| keys absent |
	keys := Smalltalk keys.
	keys do: [ :each |
		self assert: (Smalltalk includesKey: each).
		self assert: (Smalltalk at: each) == (Smalltalk at: each ifAbsent: [ self error: 'absent' ]).
		self assert: (Smalltalk bindingAt: each) == (Smalltalk bindingAt: each) ].
	self assert: (Smalltalk includesKey: keys first).
	self assert: (Smalltalk includesKey: keys last).
	absent := [ #absent ].
	#(#+ #yourself #'Object class') do: [ :each |
		self deny: (keys includes: each).
		self deny: (Smalltalk includesKey: each).
		self assert: #absent equals: (Smalltalk at: each ifAbsent: absent).
		self should: [ Smalltalk at: each ] raise: KeyNotFound ].
	self assert: ((#+ compare: keys first) < 0).
	self assert: ((#yourself compare: keys last) > 0)
]

{ #category : #tests }
SystemDictionaryTest >> testAtIfAbsentKeepsItsSemantics [
	"One lookup, the answers of includesKey: then primAt: (slice WS-K76): the value for a bound
	name, the block's value — evaluated once — for an unbound one and for a key that is no Symbol,
	a String of a bound name included."
	| var count |
	self assert: (Smalltalk at: #Object ifAbsent: [ nil ]) == Object.
	self assert: (Smalltalk at: #Smalltalk ifAbsent: [ nil ]) == Smalltalk.
	count := 0.
	self assert: #none equals: (Smalltalk at: #sdtNoSuchGlobal ifAbsent: [ count := count + 1. #none ]).
	self assert: 1 equals: count.
	self assert: #none equals: (Smalltalk at: 'Object' ifAbsent: [ #none ]).
	self assert: #none equals: (Smalltalk at: 3 ifAbsent: [ #none ]).
	self assert: #none equals: (Smalltalk at: nil ifAbsent: [ #none ]).
	self deny: (Smalltalk includesKey: 'Object').
	self should: [ Smalltalk at: #sdtNoSuchGlobal ] raise: KeyNotFound
]

{ #category : #tests }
SystemDictionaryTest >> testAKeyBoundAtRunTimeGoesToItsSortedPlace [
	"Smalltalk at:put: inserts a new key where it sorts — before the first key, between two, after
	the last —, and every key is still found; removeKey: takes it out and leaves the order."
	| names |
	names := { #'+sdt' , (Array new: 1) identityHash printString. (self freshName: 'Object class sdt'). (self freshName: 'zzsdt') } collect: [ :each | each asSymbol ].
	names do: [ :each | Smalltalk at: each put: 7 ].
	[ self testTheKeysAreSortedByName.
	names do: [ :each |
		self assert: 7 equals: (Smalltalk at: each).
		self assert: (Smalltalk includesKey: each) ].
	self assert: (Smalltalk keys first) == (names at: 1).
	self assert: (Smalltalk keys last) == (names at: 3).
	Smalltalk keys do: [ :each | self assert: (Smalltalk includesKey: each) ] ]
		ensure: [ names do: [ :each | Smalltalk removeKey: each ] ].
	names do: [ :each | self deny: (Smalltalk includesKey: each) ].
	self testTheKeysAreSortedByName
]

{ #category : #tests }
SystemDictionaryTest >> testBoundClassesIsTheWalkOfTheKeys [
	"boundClasses answers, in one pass, what the walk of Smalltalk keys with a lookup a key
	selected, in the same order: the classes bound to their own names."
	| bound |
	bound := Smalltalk boundClasses.
	self assert: bound isIdenticalTo: self walkedBoundClasses.
	self assert: (bound includes: Object).
	self assert: (bound includes: SystemDictionary).
	self deny: (bound includes: Smalltalk).
	self deny: (bound includes: Transcript)
]

{ #category : #tests }
SystemDictionaryTest >> testTheClassListsAreTheWalks [
	"allClasses is the hierarchy's sorted walk, and linkedClassNamed: the walk's detect: — for a
	bound class, an absent name, Object, which allSubclassesOf: leaves out, and a name that is no
	Symbol — on the image as it is; and the same inside a transaction."
	self assertTheClassListsAreTheWalks: #(#OrderedCollection #sdtNoSuchClass #Object #SystemDictionary).
	self assert: (Smalltalk linkedClassNamed: 'OrderedCollection') isNil.
	self assert: (Smalltalk classNamed: #sdtNoSuchClass) isNil.
	self assert: (Smalltalk classNamed: #OrderedCollection) == OrderedCollection.
	self assert: (Transaction atomic: [ Smalltalk allClasses ]) isIdenticalTo: self sortedWalk.
	self assert: (Transaction atomic: [ Smalltalk linkedClassNamed: #OrderedCollection ]) == OrderedCollection.
	self assert: (Transaction atomic: [ Smalltalk boundClasses ]) isIdenticalTo: self walkedBoundClasses
]

{ #category : #tests }
SystemDictionaryTest >> testTheClassListsFollowADeclarationABindingAndANewVersion [
	"The runtime's list is kept per code-modification epoch and class-table length. A class
	declared (primDefine:) grows the table but links nothing: listed by neither. Its publication
	(primBind) links it without growing the table — the epoch alone moves, and the list read just
	before it is stale —: listed by both. A new version under the name grows the table, then its
	publication rebinds the name and links the version beside the retired class: allClasses lists
	both, linkedClassNamed: finds the first the walk reaches, classNamed: the bound one."
	| name first second |
	name := self freshName: 'SdtVersioned'.
	first := self defineClassNamed: name.
	self assertTheClassListsAreTheWalks: { name }.
	self deny: (Smalltalk allClasses includes: first).
	self assert: (Smalltalk linkedClassNamed: name) isNil.
	first primBind.
	self assertTheClassListsAreTheWalks: { name }.
	self assert: (Smalltalk allClasses includes: first).
	self assert: (Smalltalk linkedClassNamed: name) == first.
	second := self defineClassNamed: name.
	self assertTheClassListsAreTheWalks: { name }.
	self deny: (Smalltalk allClasses includes: second).
	second primBind.
	self assertTheClassListsAreTheWalks: { name }.
	self assert: (Smalltalk allClasses includes: first).
	self assert: (Smalltalk allClasses includes: second).
	self assert: (Smalltalk classNamed: name) == second.
	self assert: (Smalltalk linkedClassNamed: name) == (self walkedClassNamed: name).
	Smalltalk removeKey: name
]

{ #category : #tests }
SystemDictionaryTest >> testTheClassListsFollowARemovalAndARebinding [
	"A removal (removeKey:) and a global rebound to another class change no class table entry —
	the epoch alone moves —: a removed class stays linked and is found by its name through the
	list; a name rebound to another class is answered by classNamed: as bound, and boundClasses
	no longer lists the class under it. A rename is refused before effect (primUpdate: takes no
	#name; a class's name is written once, when it is made), so no list can go stale by one."
	| name other class before |
	name := self freshName: 'SdtRemoved'.
	other := self freshName: 'SdtOther'.
	class := self defineClassNamed: name.
	class primBind.
	(self defineClassNamed: other) primBind.
	self assertTheClassListsAreTheWalks: { name. other }.
	self assert: (Smalltalk boundClasses includes: class).
	Smalltalk at: name put: (Smalltalk at: other).
	self assertTheClassListsAreTheWalks: { name. other }.
	self assert: (Smalltalk classNamed: name) == (Smalltalk at: other).
	self deny: (Smalltalk boundClasses includes: class).
	self assert: Smalltalk boundClasses isIdenticalTo: self walkedBoundClasses.
	Smalltalk removeKey: name.
	self assertTheClassListsAreTheWalks: { name. other }.
	self assert: (Smalltalk classNamed: name) == class.
	self assert: (Smalltalk linkedClassNamed: name) == class.
	before := Smalltalk allClasses.
	self should: [ class primUpdate: { #name -> (self freshName: 'SdtRenamed') } ] raise: InvalidDeclaration.
	self assert: name equals: (Behavior nameOf: class).
	self assert: Smalltalk allClasses isIdenticalTo: before.
	self assertTheClassListsAreTheWalks: { name. other }.
	Smalltalk removeKey: other
]
