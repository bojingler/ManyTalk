"I am a variable occurrence or declaration (mt_syntax::ast::Variable): a name, a Symbol, with the
span of the name. The pseudo-variables self, super and thisContext are VariableNodes; nil, true and
false are LiteralNodes. As a declaration I name a method argument, a block parameter or, inside a
TemporaryNode, a temporary; the Parser never declares a reserved word nor assigns to one."
Class {
	#name : #VariableNode,
	#superclass : #ProgramNode,
	#instVars : [ 'name' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
VariableNode class >> name: aSymbol start: aStart end: anEnd [
	^ self new setName: aSymbol; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
VariableNode >> setName: aSymbol [
	name := aSymbol
]

{ #category : #accessing }
VariableNode >> name [
	^ name
]

{ #category : #testing }
VariableNode >> isVariableNode [
	^ true
]

{ #category : #testing }
VariableNode >> isVariableNamed: aSymbol [
	^ name == aSymbol
]

{ #category : #testing }
VariableNode >> isReservedWord [
	^ Scanner isReservedWord: name
]

{ #category : #printing }
VariableNode >> printOn: aStream [
	aStream nextPutAll: name asString
]
