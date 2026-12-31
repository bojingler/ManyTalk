"A CodeGenerator that counts how many expressions its capture analysis looks at, and that allows a
method few captures and few bytes of names, for CodeGeneratorTest."
Class {
	#name : #CodeGeneratorCounter,
	#superclass : #CodeGenerator,
	#instVars : [ 'lookedAt' ],
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #counting }
CodeGeneratorCounter class >> lookedAtFor: aString in: aScopeAnalyser [
	"How many expressions the capture analysis looks at to compile the method aString."
	| generator |
	generator := self context: aScopeAnalyser policy: #immutable.
	generator compileMethod: (Parser parseMethod: aString).
	^ generator lookedAt
]

{ #category : #constants }
CodeGeneratorCounter class >> maxCaptures [
	^ 100
]

{ #category : #constants }
CodeGeneratorCounter class >> maxNameBytes [
	^ 1000
]

{ #category : #initialization }
CodeGeneratorCounter >> setContext: aScopeAnalyser policy: aSymbol [
	super setContext: aScopeAnalyser policy: aSymbol.
	lookedAt := 0
]

{ #category : #counting }
CodeGeneratorCounter >> lookedAt [
	^ lookedAt
]

{ #category : #'capture analysis' }
CodeGeneratorCounter >> expressionCaptures: aNode names: nameArray inClosure: aBoolean [
	lookedAt := lookedAt + 1.
	^ super expressionCaptures: aNode names: nameArray inClosure: aBoolean
]

{ #category : #inlining }
CodeGeneratorCounter >> inlineShapeOf: aSendNode [
	"What makesClosure: looks at: every send in the blocks of a form."
	lookedAt := lookedAt + 1.
	^ super inlineShapeOf: aSendNode
]
