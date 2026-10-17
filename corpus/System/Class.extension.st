Extension { #name : #Class }

{ #category : #'*System' }
Class >> classVarNamed: aString [
	"The value of the class variable aString declared by the receiver or a superclass (§28.1).
	The read is compiled in the receiver's scope, so it is exactly the read a method of the
	class makes. KeyNotFound when no such class variable is visible."
	^ Compiler evaluate: (self visibleClassVariableNamed: aString) for: self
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
