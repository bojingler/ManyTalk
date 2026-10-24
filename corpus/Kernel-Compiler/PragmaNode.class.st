"I am a method pragma <selector literal ...> (mt_syntax::ast::Pragma): the selector (a Symbol:
primitive:, primitive:module:error:, conforms:, a unary foo or a binary +) and one literal
argument per keyword part — LiteralNodes and LiteralArrayNodes; inside a primitive: pragma a bare
identifier is a #symbol literal (error: ec). My span runs from < to > inclusive. The primitive
declaration is read by the back end (a numbered primitive is PolicyRules' rejection, ADR-004); the
other pragmas become PragmaModels of the method (B.2)."
Class {
	#name : #PragmaNode,
	#superclass : #ProgramNode,
	#instVars : [ 'selector', 'arguments' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
PragmaNode class >> selector: aSymbol arguments: anArray start: aStart end: anEnd [
	^ self new setSelector: aSymbol arguments: anArray; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
PragmaNode >> setSelector: aSymbol arguments: anArray [
	selector := aSymbol.
	arguments := anArray
]

{ #category : #accessing }
PragmaNode >> selector [
	^ selector
]

{ #category : #accessing }
PragmaNode >> arguments [
	"The literal arguments, an Array of LiteralNodes and LiteralArrayNodes."
	^ arguments
]

{ #category : #testing }
PragmaNode >> isPragmaNode [
	^ true
]

{ #category : #testing }
PragmaNode >> isPrimitive [
	"Whether the pragma is a primitive declaration (its selector starts with primitive:)."
	^ selector asString beginsWith: 'primitive:'
]

{ #category : #printing }
PragmaNode >> printOn: aStream [
	aStream nextPut: $<; nextPutAll: selector asString.
	arguments do: [ :each | aStream space; print: each ].
	aStream nextPut: $>
]
