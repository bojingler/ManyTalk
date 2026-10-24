"I am one declaration inside a temporaries bar (mt_syntax::ast::Temporary), with its form of
ADR-012 §1: #binding for a plain | x | (an assign-once binding under the #immutable package policy,
a mutable cell under #classic), #cell for | var x | (a mutable lexical cell; my span starts at the
marker var), and #initialised for | x := expr | (a binding bound to the initialiser, a primary,
before the first statement). The Parser records the form; what it means — the assign-once rule, the
policy, the slot kind — is the back end's (BindingRules, ScopeAnalyser). variable is the declared
VariableNode, initialiser the expression of an #initialised declaration or nil."
Class {
	#name : #TemporaryNode,
	#superclass : #ProgramNode,
	#instVars : [ 'variable', 'form', 'initialiser' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
TemporaryNode class >> variable: aVariableNode form: aSymbol initialiser: aNode start: aStart end: anEnd [
	^ self new setVariable: aVariableNode form: aSymbol initialiser: aNode; setStart: aStart end: anEnd; yourself
]

{ #category : #'instance creation' }
TemporaryNode class >> plain: aVariableNode [
	"A plain declaration | x |, covering the variable's span."
	^ self variable: aVariableNode form: #binding initialiser: nil start: aVariableNode start end: aVariableNode end
]

{ #category : #initialization }
TemporaryNode >> setVariable: aVariableNode form: aSymbol initialiser: aNode [
	variable := aVariableNode.
	form := aSymbol.
	initialiser := aNode
]

{ #category : #accessing }
TemporaryNode >> variable [
	^ variable
]

{ #category : #accessing }
TemporaryNode >> name [
	^ variable name
]

{ #category : #accessing }
TemporaryNode >> form [
	"#binding, #initialised or #cell."
	^ form
]

{ #category : #accessing }
TemporaryNode >> initialiser [
	"The initialiser of an #initialised declaration, or nil."
	^ initialiser
]

{ #category : #testing }
TemporaryNode >> isTemporaryNode [
	^ true
]

{ #category : #testing }
TemporaryNode >> isCell [
	^ form == #cell
]

{ #category : #testing }
TemporaryNode >> isInitialised [
	^ form == #initialised
]

{ #category : #printing }
TemporaryNode >> printOn: aStream [
	"name, var name or name := initialiser, the form of the Rust parser's tests."
	form == #cell ifTrue: [ aStream nextPutAll: 'var ' ].
	aStream nextPutAll: variable name asString.
	form == #initialised ifTrue: [ aStream nextPutAll: ' := '; print: initialiser ]
]
