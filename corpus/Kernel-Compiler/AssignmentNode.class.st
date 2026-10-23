"I am an assignment target := value (mt_syntax::ast::Expression::Assignment): the target is a
VariableNode (never a reserved word, which the Parser rejects), the value any expression. My span
runs from the target to the end of the value. Whether the target may be stored into — never an
argument or a binding (ADR-004, ADR-012 §2) — is PolicyRules' and BindingRules' to decide."
Class {
	#name : #AssignmentNode,
	#superclass : #ProgramNode,
	#instVars : [ 'variable', 'value' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
AssignmentNode class >> variable: aVariableNode value: aNode start: aStart end: anEnd [
	^ self new setVariable: aVariableNode value: aNode; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
AssignmentNode >> setVariable: aVariableNode value: aNode [
	variable := aVariableNode.
	value := aNode
]

{ #category : #accessing }
AssignmentNode >> variable [
	"The assigned VariableNode."
	^ variable
]

{ #category : #accessing }
AssignmentNode >> value [
	"The assigned expression."
	^ value
]

{ #category : #testing }
AssignmentNode >> isAssignmentNode [
	^ true
]

{ #category : #printing }
AssignmentNode >> printOn: aStream [
	aStream nextPut: $(; print: variable; nextPutAll: ' := '; print: value; nextPut: $)
]
