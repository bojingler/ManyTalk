"I am the root of the syntax tree the Parser builds (ADR-021 B.1), the mirror of mt_syntax::ast: a
MethodNode or a DoItNode at the top, SequenceNode bodies of TemporaryNodes and statements,
ReturnNode, AssignmentNode, SendNode, CascadeNode, BlockNode, LiteralNode, LiteralArrayNode,
BraceArrayNode, VariableNode and PragmaNode. Every node records the byte span it was parsed from —
start and end, 0-based offsets into the UTF-8 encoding of the source, half-open, exactly a Rust
Span — so that a CompileError points where the Rust compiler points and a BlockModel's source span
(B.2) lowers to the same slot values; the one-based line and column of a span are counted on demand
(Scanner lineAndColumnOf:in:).

The nodes are identity objects, built once by the Parser and never changed afterwards (ADR-009 P8:
the back end reads the tree and keeps its own analysis beside it, as mt_compiler does with
BindingAnalysis and its scopes, keyed by the nodes' spans). They are not values, although the back
end only reads them, for three reasons: the tree never crosses a boundary — a callback of the
fixpoint's parallelCollect: answers a MethodModel, the value, never a tree (B.5) —; a value's
equality would compare the Arrays of children by identity (§1.4), so two parses of one text would
not be equal anyway, and the tests compare trees by their printString; and the Parser must widen a
parenthesised expression's span to its parentheses after the node exists (Parser::set_span), which a
completed value forbids. Names are Symbols (selectors, variables) as the compiled code's are.

Notes for the back end, from mt_syntax::ast: the pseudo-variables self, super and thisContext are
VariableNodes (a SendNode whose receiver is the VariableNode super is a super send); nil, true and
false are LiteralNodes, and may also appear as unary selectors (RBCondition true), which PolicyRules
rejects; the Parser guarantees that no reserved word is an assignment target, an argument or a
temporary; keyword selectors are joined (#at:put:) and a SendNode's kind — #unary, #binary or
#keyword — fixes its arity; statements after a ^ are kept, and a ^ may be a BraceArrayNode element,
both for PolicyRules to reject; a CascadeNode holds the receiver of its first message and every
message as a SendNode without a receiver. printOn: renders a node in the compact prefix form of the
Rust parser's tests ((a foo: b), [1 args, 0 temps, 1 stmts], {2})."
Class {
	#name : #ProgramNode,
	#superclass : #IdentityObject,
	#instVars : [ 'start', 'end' ],
	#category : 'Kernel-Compiler'
}

{ #category : #accessing }
ProgramNode >> start [
	"The byte offset of the node's first byte in the source (0-based)."
	^ start
]

{ #category : #accessing }
ProgramNode >> end [
	"The byte offset one past the node's last byte."
	^ end
]

{ #category : #accessing }
ProgramNode >> sourceIn: aString [
	"The text of aString the node covers (Span::slice)."
	^ Scanner textOf: aString from: start to: end
]

{ #category : #initialization }
ProgramNode >> setStart: aStart end: anEnd [
	"The Parser's: a node's span is set once, and widened to its parentheses when it is
	parenthesised (Parser::set_span)."
	start := aStart.
	end := anEnd
]

{ #category : #testing }
ProgramNode >> isMethodNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isDoItNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isSequenceNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isReturnNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isAssignmentNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isSendNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isCascadeNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isBlockNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isLiteralNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isLiteralArrayNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isBraceArrayNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isVariableNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isTemporaryNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isPragmaNode [
	^ false
]

{ #category : #testing }
ProgramNode >> isVariableNamed: aSymbol [
	"Whether the node is the variable aSymbol (super, for instance)."
	^ false
]

{ #category : #printing }
ProgramNode >> printStatementsOf: anArray on: aStream [
	"The statements separated by periods, for the renderings of sequences and brace arrays."
	anArray do: [ :each | each printOn: aStream ] separatedBy: [ aStream nextPutAll: '. ' ]
]
