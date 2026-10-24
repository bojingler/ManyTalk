"I am the body of a method, a doit or a block: the declared temporaries (TemporaryNodes with their
forms, ADR-012 §1) and the statements — expression nodes and ReturnNodes — in order. The Rust AST
keeps both lists on the enclosing node; ADR-021 B.1 names me as the node the back end's scope
analysis works on. My span runs from the first temporary or statement to the end of the last
statement (empty: the position where the body would be)."
Class {
	#name : #SequenceNode,
	#superclass : #ProgramNode,
	#instVars : [ 'temporaries', 'statements' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
SequenceNode class >> temporaries: temporaryNodes statements: statementNodes start: aStart end: anEnd [
	^ self new setTemporaries: temporaryNodes statements: statementNodes; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
SequenceNode >> setTemporaries: temporaryNodes statements: statementNodes [
	temporaries := temporaryNodes.
	statements := statementNodes
]

{ #category : #accessing }
SequenceNode >> temporaries [
	"The TemporaryNodes, an Array."
	^ temporaries
]

{ #category : #accessing }
SequenceNode >> statements [
	"The statements, an Array of expression nodes and ReturnNodes."
	^ statements
]

{ #category : #testing }
SequenceNode >> isSequenceNode [
	^ true
]

{ #category : #printing }
SequenceNode >> printOn: aStream [
	temporaries isEmpty ifFalse: [
		aStream nextPutAll: '| '.
		temporaries do: [ :each | each printOn: aStream ] separatedBy: [ aStream space ].
		aStream nextPutAll: ' | ' ].
	self printStatementsOf: statements on: aStream
]
