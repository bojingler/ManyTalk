"I am one aspect of the image's code that a tool depends on (ADR-035 K.2, K5 (a): the classic dependents protocol; the administrator's decision D140; slice WS-MV1): an immutable value naming code by place, never by object — a method that changes is a new CompiledMethod, so a dependent of the object would miss it. I stand for the model of classic Smalltalk's dependents: anAspect addDependent: aDependent registers the dependent with me, removeDependent: drops it, and the change that touches me reaches it as VisualWorks' update: aKind with: aSystemChange from: anAspect — my kind as the aspect symbol, the change as its parameter, I as the model that sends it. The table of dependents is no global (ADR-014): SystemChangeNotifier's service keeps it (CodeRegistry), so that notifications follow the one order of the changes; SystemChangeNotifier subscribe: stays, a dependent of every aspect.

My kinds (kinds), each made by a class-side message:
- #method — a method's source and category: CodeAspect method: #area class: #Shape side: #instance;
- #definition, #comment — a class's Tonel header and comment (definitionOf:, commentOf:), and #protocols — one side's protocols (protocolsOf:side:);
- #classes — the classes of a package (classesOf:), #packageRecord — a package's record, its requires and comment (packageRecordOf:), #packages — the list of packages (packages);
- #implementors and #senders — the query lists of a selector (implementorsOf:, sendersOf:), #references — the methods that refer to a class (referencesTo:), the class's name the one it was defined under (Behavior nameOf:, since slice WS-K43);
- #class and #package, coarse — anything of a whole class, either side (wholeClass:), or of a whole package (wholePackage:), the aspects a bounded registry coarsens to (coarse).

aspectsTouchedBy:packageOf: answers, most specific first, the aspects a change touches (K.2's matching): a method change its method; its side's protocols when a selector came or went or its category changed; the implementors of its selector when it came or went; the senders of every selector and the references to every class the replaced or the new method names in its literal frame (blocks' included; the replaced method's as its record keeps them, SystemChange >> previousNames); its class and its package, the extension packages of either method's category too. A class change its definition, comment, its package's classes, its class and its package, and — a definition, a declaration, a new version or a removal — the implementors, senders and references lists of the methods it added, replaced or removed, which the record keeps (SystemChange >> lists; the review of slice WS-MV1, m2); a global's binding the references to it and the class of its name; a package change its record, the packages, its classes and the package — a record redefined in place (#packageChanged, slice WS-K42) its record, the packages and the package, its classes being as they were. What a class's removal or new version and a package's removal end besides is the registry's (CodeRegistry >> deliver:).

I define no =, hash or new of my own (spec §1.7.4); my factories build me over basicNew and complete."
Class {
	#name : #CodeAspect,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #className, #side, #selector, #package ],
	#category : 'System'
}

{ #category : #constants }
CodeAspect class >> kinds [
	"Every kind an aspect may have (the class comment; ADR-035 K.2)."
	^ #(#method #definition #comment #protocols #classes #packageRecord #packages #implementors #senders #references #class #package)
]

{ #category : #'instance creation' }
CodeAspect class >> kind: aKind className: aClassNameOrNil side: aSideOrNil selector: aSelectorOrNil package: aPackageOrNil [
	"The aspect of the given parts, names as Symbols; InvalidArgument for an unknown kind or side."
	(self kinds includes: aKind) ifFalse: [ ^ InvalidArgument signal: 'an aspect kind is one of ', self kinds printString ].
	(aSideOrNil isNil or: [ aSideOrNil == #instance or: [ aSideOrNil == #class ] ]) ifFalse: [ ^ InvalidArgument signal: 'a side is #instance or #class' ].
	^ self basicNew
		setKind: aKind
		className: (aClassNameOrNil ifNotNil: [ :each | each asSymbol ])
		side: aSideOrNil
		selector: (aSelectorOrNil ifNotNil: [ :each | each asSymbol ])
		package: (aPackageOrNil ifNotNil: [ :each | each asSymbol ]);
		complete
]

{ #category : #'instance creation' }
CodeAspect class >> method: aSelector class: aClassName side: aSide [
	"A method: its source and its category (K.2's example: CodeAspect method: #area class: #Shape side: #instance)."
	^ self kind: #method className: aClassName side: aSide selector: aSelector package: nil
]

{ #category : #'instance creation' }
CodeAspect class >> definitionOf: aClassName [
	"A class's definition, its Tonel header."
	^ self kind: #definition className: aClassName side: nil selector: nil package: nil
]

{ #category : #'instance creation' }
CodeAspect class >> commentOf: aClassName [
	"A class's comment."
	^ self kind: #comment className: aClassName side: nil selector: nil package: nil
]

{ #category : #'instance creation' }
CodeAspect class >> protocolsOf: aClassName side: aSide [
	"The protocols of one side of a class: which selectors it defines under which category."
	^ self kind: #protocols className: aClassName side: aSide selector: nil package: nil
]

{ #category : #'instance creation' }
CodeAspect class >> classesOf: aPackageName [
	"The classes of a package."
	^ self kind: #classes className: nil side: nil selector: nil package: aPackageName
]

{ #category : #'instance creation' }
CodeAspect class >> packageRecordOf: aPackageName [
	"A package's record: its requirements and its comment."
	^ self kind: #packageRecord className: nil side: nil selector: nil package: aPackageName
]

{ #category : #'instance creation' }
CodeAspect class >> packages [
	"The list of the packages."
	^ self kind: #packages className: nil side: nil selector: nil package: nil
]

{ #category : #'instance creation' }
CodeAspect class >> implementorsOf: aSelector [
	"The implementors of a selector, a query list."
	^ self kind: #implementors className: nil side: nil selector: aSelector package: nil
]

{ #category : #'instance creation' }
CodeAspect class >> sendersOf: aSelector [
	"The senders of a selector, a query list: the methods whose literal frame names it."
	^ self kind: #senders className: nil side: nil selector: aSelector package: nil
]

{ #category : #'instance creation' }
CodeAspect class >> referencesTo: aClassName [
	"The references to a class, a query list: the methods whose literal frame holds its binding."
	^ self kind: #references className: aClassName side: nil selector: nil package: nil
]

{ #category : #'instance creation' }
CodeAspect class >> wholeClass: aClassName [
	"Coarse: anything of a whole class, either side."
	^ self kind: #class className: aClassName side: nil selector: nil package: nil
]

{ #category : #'instance creation' }
CodeAspect class >> wholePackage: aPackageName [
	"Coarse: anything of a whole package."
	^ self kind: #package className: nil side: nil selector: nil package: aPackageName
]

{ #category : #matching }
CodeAspect class >> aspectsTouchedBy: aSystemChange packageOf: aBlock [
	"The aspects aSystemChange touches, most specific first, without repetition (the class comment; ADR-035 K.2's matching). aBlock answers the package an extension category names — the installed or the replaced method's category given, a Symbol or nil — or nil: the notifier's, which knows the packages' names."
	| aspects add kind class |
	aspects := OrderedCollection new.
	add := [ :anAspect | (aspects includes: anAspect) ifFalse: [ aspects add: anAspect ] ].
	kind := aSystemChange kind.
	class := aSystemChange className.
	"A file on disk that differs from the image (ADR-035 K.8; slice WS-MV5): its target's own aspects, the whole class and the package; no list, since the image's code did not change."
	aSystemChange isOnDisk ifTrue: [
		kind == #methodOnDisk ifTrue: [ add value: (self method: aSystemChange selector class: class side: aSystemChange side) ].
		kind == #classOnDisk ifTrue: [
			add value: (self definitionOf: class).
			add value: (self commentOf: class) ].
		kind == #packageOnDisk
			ifTrue: [
				add value: (self packageRecordOf: class).
				add value: (self wholePackage: class) ]
			ifFalse: [
				add value: (self wholeClass: class).
				aSystemChange package isNil ifFalse: [ add value: (self wholePackage: aSystemChange package) ] ].
		^ aspects asArray ].
	aSystemChange isMethodChange ifTrue: [ | names |
		names := aSystemChange previousNames.
		add value: (self method: aSystemChange selector class: class side: aSystemChange side).
		(kind ~~ #methodChanged or: [ (self categoryOf: aSystemChange method) ~= aSystemChange previousCategory ])
			ifTrue: [ add value: (self protocolsOf: class side: aSystemChange side) ].
		kind ~~ #methodChanged ifTrue: [ add value: (self implementorsOf: aSystemChange selector) ].
		(self selectorsNamedBy: aSystemChange method) do: [ :selector | add value: (self sendersOf: selector) ].
		names isNil ifFalse: [ (names at: 1) do: [ :selector | add value: (self sendersOf: selector) ] ].
		(self classesReferredToBy: aSystemChange method) do: [ :name | add value: (self referencesTo: name) ].
		names isNil ifFalse: [ (names at: 2) do: [ :name | add value: (self referencesTo: name) ] ].
		add value: (self wholeClass: class).
		aSystemChange package isNil ifFalse: [ add value: (self wholePackage: aSystemChange package) ].
		{ self categoryOf: aSystemChange method. aSystemChange previousCategory } do: [ :each |
			(aBlock value: each) ifNotNil: [ :package | add value: (self wholePackage: package) ] ].
		[ :bound |
			(bound ~~ nil and: [ (Behavior isClass: bound) and: [ (Behavior packageOf: bound) notNil ] ]) ifTrue: [ add value: (self wholePackage: (Behavior packageOf: bound)) ] ]
				value: (Smalltalk at: class ifAbsent: [ nil ]).
		^ aspects asArray ].
	aSystemChange isClassChange ifTrue: [
		add value: (self definitionOf: class).
		add value: (self commentOf: class).
		aSystemChange package isNil ifFalse: [ add value: (self classesOf: aSystemChange package) ].
		aSystemChange lists do: add.
		add value: (self wholeClass: class).
		aSystemChange package isNil ifFalse: [ add value: (self wholePackage: aSystemChange package) ].
		"The methods that came along with a change in place, each by itself (CodeRegistry >> deliver:light:)."
		kind == #classChanged ifTrue: [
			aSystemChange methodsAlong do: [ :each | add value: (self method: (each at: 3) class: (each at: 1) side: (each at: 2)) ] ].
		^ aspects asArray ].
	aSystemChange isPackageChange ifTrue: [
		add value: (self packageRecordOf: class).
		add value: self packages.
		kind == #packageChanged ifFalse: [ add value: (self classesOf: class) ].
		add value: (self wholePackage: class).
		^ aspects asArray ].
	kind == #globalBound ifTrue: [
		add value: (self referencesTo: class).
		add value: (self wholeClass: class) ].
	^ aspects asArray
]

{ #category : #matching }
CodeAspect class >> listsOfMethodsOf: someClasses do: aBlock [
	"Evaluate aBlock with the query lists the methods of someClasses, either side, are in — the implementors of their selectors, the senders of what their literal frames name, the references to the classes they name —: what a class's definition, new version or removal changes in those lists (the review of slice WS-MV1, m2)."
	someClasses do: [ :each |
		{ each. (Behavior classOf: each) } do: [ :behavior |
			(Behavior methodDictionaryOf: behavior) keysAndValuesDo: [ :selector :method |
				aBlock value: (self implementorsOf: selector).
				(self selectorsNamedBy: method) do: [ :sent | aBlock value: (self sendersOf: sent) ].
				(self classesReferredToBy: method) do: [ :name | aBlock value: (self referencesTo: name) ] ] ] ]
]

{ #category : #matching }
CodeAspect class >> categoryOf: aCompiledMethodOrNil [
	"A method's category as a Symbol, or nil."
	aCompiledMethodOrNil isNil ifTrue: [ ^ nil ].
	^ aCompiledMethodOrNil category ifNotNil: [ :each | each asSymbol ]
]

{ #category : #matching }
CodeAspect class >> selectorsNamedBy: aCompiledCode [
	"The Symbols the literal frame of aCompiledCode — a CompiledMethod or a CompiledBlock — or of its blocks names: what makes it a sender (PackageManager sendersOf: reads the same frames)."
	| found |
	found := OrderedCollection new.
	self literalsOf: aCompiledCode do: [ :each | ((each isKindOf: Symbol) and: [ (found includes: each) not ]) ifTrue: [ found add: each ] ].
	^ found
]

{ #category : #matching }
CodeAspect class >> classesReferredToBy: aCompiledCode [
	"The names of the classes whose global binding the literal frame of aCompiledCode, or of its blocks, holds — the binding Smalltalk bindingAt: answers, compared by identity (ToolSession's code.references), a read-only Array whose first two elements are the name and a class of that name —, a class removed since included (its binding keeps its value, §28.6.6)."
	| found |
	found := OrderedCollection new.
	self literalsOf: aCompiledCode do: [ :each |
		(each isArray and: [ each size >= 2 and: [ (each at: 1) isKindOf: Symbol ] ]) ifTrue: [ | name |
			name := each at: 1.
			((found includes: name) not and: [ (Behavior isClass: (each at: 2)) and: [ (Behavior nameOf: (each at: 2)) asSymbol == name and: [ (Smalltalk includesKey: name) not or: [ (Smalltalk bindingAt: name) == each ] ] ] ])
				ifTrue: [ found add: name ] ] ].
	^ found
]

{ #category : #matching }
CodeAspect class >> literalsOf: aCompiledCode do: aBlock [
	"Evaluate aBlock with every literal of aCompiledCode and of its blocks, nested ones included."
	aCompiledCode isNil ifTrue: [ ^ self ].
	aCompiledCode literals do: [ :each |
		each class == CompiledBlock
			ifTrue: [ self literalsOf: each do: aBlock ]
			ifFalse: [ aBlock value: each ] ]
]

{ #category : #initialization }
CodeAspect >> setKind: aKind className: aClassName side: aSide selector: aSelector package: aPackage [
	kind := aKind.
	className := aClassName.
	side := aSide.
	selector := aSelector.
	package := aPackage
]

{ #category : #accessing }
CodeAspect >> kind [
	"One of CodeAspect kinds: the aspect symbol of update:with:from:."
	^ kind
]

{ #category : #accessing }
CodeAspect >> className [
	"The class's name (its instance side), or nil."
	^ className
]

{ #category : #accessing }
CodeAspect >> side [
	"#instance or #class for a method or protocols aspect, nil otherwise."
	^ side
]

{ #category : #accessing }
CodeAspect >> selector [
	"The selector of a method, implementors or senders aspect, or nil."
	^ selector
]

{ #category : #accessing }
CodeAspect >> package [
	"The package's name for a classes, packageRecord or package aspect, or nil."
	^ package
]

{ #category : #testing }
CodeAspect >> isCoarse [
	"Whether I am a whole class or a whole package."
	^ kind == #class or: [ kind == #package ]
]

{ #category : #testing }
CodeAspect >> isOfClass [
	"Whether I name a part of one class — a method, the definition, the comment, a side's protocols —, which coarsens to the whole class."
	^ #(#method #definition #comment #protocols) includes: kind
]

{ #category : #accessing }
CodeAspect >> coarse [
	"The coarse aspect that covers me: the whole class of a part of one class, else myself."
	^ self isOfClass ifTrue: [ self class wholeClass: className ] ifFalse: [ self ]
]

{ #category : #testing }
CodeAspect >> names: aName [
	"Whether I name the class or the package aName (a removal ends the registrations that do)."
	| symbol |
	symbol := aName asSymbol.
	^ className == symbol or: [ package == symbol ]
]

{ #category : #dependents }
CodeAspect >> addDependent: aDependent [
	"Register aDependent — a CodeDependent, or an ActorReference or a SharedQueue's SharedReference standing for itself — with me, explicitly, from now on (K.2: watch's half): the change that touches me reaches it as update:with:from:. A one-way message to the notifier, ordered with the caller's own changes. Answers aDependent."
	^ self addDependent: aDependent base: nil implicit: false
]

{ #category : #dependents }
CodeAspect >> addDependent: aDependent base: aSeqOrNil [
	"Register aDependent explicitly with the base aSeqOrNil — the stream's seq when it read me (SystemChangeNotifier latestSeq before the read) —: a change of me after it that came before the registration is delivered at once."
	^ self addDependent: aDependent base: aSeqOrNil implicit: false
]

{ #category : #dependents }
CodeAspect >> addDependent: aDependent base: aSeqOrNil implicit: aBoolean [
	"Register aDependent with me (SystemChangeNotifier register:for:base:implicit:): implicit for a read's registration, which a bounded registry drops before an explicit one (K.2's bounds). Answers aDependent."
	SystemChangeNotifier register: self for: aDependent base: aSeqOrNil implicit: aBoolean.
	^ aDependent
]

{ #category : #dependents }
CodeAspect >> removeDependent: aDependent [
	"Drop aDependent's registration with me (a one-way message). Answers aDependent."
	SystemChangeNotifier unregister: self for: aDependent.
	^ aDependent
]

{ #category : #printing }
CodeAspect >> printOn: aStream [
	aStream nextPutAll: 'CodeAspect('; print: kind.
	className isNil ifFalse: [ aStream space; nextPutAll: className asString ].
	side == #class ifTrue: [ aStream nextPutAll: ' class' ].
	selector isNil ifFalse: [ aStream nextPutAll: ' #'; nextPutAll: selector asString ].
	package isNil ifFalse: [ aStream nextPutAll: ' in '; nextPutAll: package asString ].
	aStream nextPut: $)
]
