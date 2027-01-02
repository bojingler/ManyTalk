Extension { #name : #Class }

{ #category : #'*System' }
Class >> classVarNamed: aString [
	"The value of the class variable aString declared by the receiver or a superclass (§28.1).
	The read is compiled in the receiver's scope, so it is exactly the read a method of the
	class makes. KeyNotFound when no such class variable is visible."
	^ Compiler evaluate: (self visibleClassVariableNamed: aString) for: self
]

{ #category : #'*System' }
Class >> classVarIsBound: aString [
	"Whether the class variable aString declared by the receiver or a superclass has a value (§4.9.4):
	false for a once variable before its first store, whose rule this does not evaluate; true for
	every other. KeyNotFound when no such class variable is visible."
	| facility |
	facility := (self classVariableBindingAt: (self visibleClassVariableNamed: aString) asSymbol) at: 2.
	^ (facility isKindOf: WriteOnce) not or: [ facility isBound ]
]

{ #category : #'*System' }
Class >> classVarNamed: aString put: anObject [
	"Store anObject into the class variable aString declared by the receiver or a superclass
	(§28.1); answers anObject. Reflection does not bypass the protection of class-side state
	(§4.9, ADR-014 §1): the store is compiled as an assignment in the receiver's scope and meets
	the barrier an assignment meets, before effect — ImmutableError for a sealed binding (a
	class variable not declared var, once its class side is sealed), BoundaryViolation for a
	value that may not be shared (ADR-011 E.3). Forbidden inside a transaction, like every
	compilation."
	(Compiler
		evaluate: '[ :classVariableValue | ', (self visibleClassVariableNamed: aString), ' := classVariableValue ]'
		for: self) value: anObject.
	^ anObject
]

{ #category : #'*System' }
Class >> visibleClassVariableNamed: aString [
	"aString (a String or a Symbol) as the name of a class variable the receiver or a superclass
	declares, or KeyNotFound: only a declared name ever reaches the compiler."
	| name |
	name := aString asSymbol.
	(self withAllSuperclasses anySatisfy: [ :each |
		each classVariableNames anySatisfy: [ :declared | declared asSymbol == name ] ])
			ifFalse: [ ^ KeyNotFound signalFor: aString ].
	^ name asString
]

{ #category : #'*System' }
Class >> primBind [
	"Publish the receiver, a class Behavior primDefine: answered, under its name (Class >>
	privateBind, the primitive method, says how and what it refuses; ADR-021 C.3, C.5) and announce
	it to SystemChangeNotifier (slice WS-MV1; ADR-035 K.2): #classVersioned when the name was bound
	to another class, whose new version the receiver is (§28.6.6), #classDefined otherwise.
	PackageManager's sequences call privateBind and announce their own record. Since slice
	WS-MV3b (ADR-035 K.4 item 6) a workspace's evaluation or test run is refused with
	CodeChangeConflict, before any effect, when the name's latest change — or, over a class bound
	to it, the latest change of one of that class's methods — was another writer's
	(SystemChangeNotifier conflictOfEvaluationForName:methods:)."
	| bound |
	bound := Smalltalk at: (Behavior nameOf: self) asSymbol ifAbsent: [ nil ].
	(SystemChangeNotifier conflictOfEvaluationForName: (Behavior nameOf: self) methods: (bound ~~ nil and: [ (Behavior isClass: bound) ])) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	SystemChangeNotifier changing: 1 during: [ | before |
		before := RuntimeDiagnostics codeModificationEpoch.
		self privateBind.
		(bound ~~ nil and: [ (Behavior isClass: bound) and: [ bound ~~ self ] ])
			ifTrue: [ SystemChangeNotifier notify: (SystemChange kind: #classVersioned ofClass: self replacing: bound since: before advances: 1) ]
			ifFalse: [ SystemChangeNotifier notify: (SystemChange kind: #classDefined ofClass: self replacing: nil since: before advances: 1) ] ]
]

{ #category : #'*System' }
Class >> primUpdate: aClassUpdate [
	"Apply the ordinary header changes of ADR-021 C.4 in place (Class >> privateUpdate:, the
	primitive method, says which and what it refuses) and announce them to SystemChangeNotifier
	as #classChanged (slice WS-MV1; ADR-035 K.2). PackageManager's ordinary header change calls
	privateUpdate: and announces its own record. Since slice WS-MV3b a workspace's evaluation or
	test run is refused with CodeChangeConflict, before any effect, when another writer changed the
	class last (SystemChangeNotifier conflictOfEvaluationForName:methods:)."
	(SystemChangeNotifier conflictOfEvaluationForName: (Behavior nameOf: self) methods: false) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	SystemChangeNotifier changing: 1 during: [ | before |
		before := RuntimeDiagnostics codeModificationEpoch.
		self privateUpdate: aClassUpdate.
		SystemChangeNotifier notify: (SystemChange kind: #classChanged ofClass: self since: before advances: 1) ]
]
