"I am a message send (mt_syntax::ast::Expression::Send): a receiver, a selector (a Symbol, keyword
parts joined: #at:put:), the arguments and the kind — #unary, #binary or #keyword —, which fixes
the arity. My span runs from the receiver to the end of the last argument (or the unary selector).
A send whose receiver is the VariableNode super is a super send. Inside a CascadeNode I am one
message: my receiver is nil, the cascade's receiver applies, and my span runs from the selector to
the end of the last argument (mt_syntax::ast::Message)."
Class {
	#name : #SendNode,
	#superclass : #ProgramNode,
	#instVars : [ 'receiver', 'selector', 'arguments', 'kind' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
SendNode class >> receiver: aNode selector: aSymbol arguments: anArray kind: aKind start: aStart end: anEnd [
	^ self new setReceiver: aNode selector: aSymbol arguments: anArray kind: aKind; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
SendNode >> setReceiver: aNode selector: aSymbol arguments: anArray kind: aKind [
	receiver := aNode.
	selector := aSymbol.
	arguments := anArray.
	kind := aKind
]

{ #category : #accessing }
SendNode >> receiver [
	"The receiver expression; nil for a cascade's message."
	^ receiver
]

{ #category : #accessing }
SendNode >> selector [
	^ selector
]

{ #category : #accessing }
SendNode >> arguments [
	"The argument expressions, an Array."
	^ arguments
]

{ #category : #accessing }
SendNode >> kind [
	"#unary, #binary or #keyword."
	^ kind
]

{ #category : #accessing }
SendNode >> numArgs [
	^ arguments size
]

{ #category : #testing }
SendNode >> isSendNode [
	^ true
]

{ #category : #testing }
SendNode >> isCascadeMessage [
	"Whether the node is a message of a CascadeNode (no receiver of its own)."
	^ receiver isNil
]

{ #category : #testing }
SendNode >> isSuperSend [
	^ receiver notNil and: [ receiver isVariableNamed: #super ]
]

{ #category : #printing }
SendNode >> printOn: aStream [
	"(receiver selector arguments) in the prefix form of the Rust parser's tests; a cascade
	message prints as selector arguments."
	receiver isNil ifFalse: [ aStream nextPut: $(; print: receiver; space ].
	aStream nextPutAll: selector asString.
	arguments do: [ :each | aStream space; print: each ].
	receiver isNil ifFalse: [ aStream nextPut: $) ]
]
