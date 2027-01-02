"PolicyRules against the negative tests of mt-compiler's tests/policy.rs for the seven rules of
ADR-004 the permissive parser does not enforce (ADR-021 B.1, slice WS-B6.1): every case the Rust
tests assert — statements after a return, a return in a brace array, reserved words as unary
selectors, stores into method arguments, block parameters, binding-block parameters and loop
variables, stores into reserved words and reserved words declared (from hand-built trees, as the
Rust test builds them), numbered primitives, super as a value — rejected with the same rule, the
same span (excerpt) and the same message, and the constructions beside them accepted. The six
binding rules of ADR-012 §2 are slice WS-B6.2's BindingRulesTest."
Class {
	#name : #PolicyRulesTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
PolicyRulesTest >> violationIn: aString [
	^ PolicyRules violationIn: (Parser parseMethod: aString)
]

{ #category : #helpers }
PolicyRulesTest >> assertPolicy: aString rule: aRule excerpt: anExcerpt [
	"The source is rejected with the rule, pointing at the excerpt, with a message."
	| error |
	error := self violationIn: aString.
	self assert: error notNil description: aString , ' was accepted'.
	self assert: error rule equals: aRule.
	self assert: error isPolicy.
	self assert: error kind equals: #policy.
	self assert: (error excerptIn: aString) equals: anExcerpt.
	self deny: error problem isEmpty.
	^ error
]

{ #category : #helpers }
PolicyRulesTest >> assertAccepted: aString [
	| error |
	error := self violationIn: aString.
	self assert: error isNil description: (error isNil ifTrue: [ '' ] ifFalse: [ aString , ': ' , error messageText ])
]

{ #category : #tests }
PolicyRulesTest >> testStatementsAfterReturn [
	| rule error |
	rule := #statementAfterReturn.
	self assertPolicy: 'foo ^ 1. self bar' rule: rule excerpt: 'self bar'.
	self assertPolicy: 'foo ^ 1. ^ 2' rule: rule excerpt: '^ 2'.
	self assertPolicy: 'foo [ ^ 1. 2 ] value' rule: rule excerpt: '2'.
	self assertPolicy: 'foo true ifTrue: [ ^ 1. 2 ]' rule: rule excerpt: '2'.
	self assertPolicy: 'foo ^ [ ^ 1. 2 ]' rule: rule excerpt: '2'.
	self assertPolicy: 'foo ^ [ :a | a. ^ 1. 2 ]' rule: rule excerpt: '2'.
	error := PolicyRules violationIn: (Parser parseDoIt: '^ 1. 2').
	self assert: error rule equals: rule.
	self assertAccepted: 'foo true ifTrue: [ ^ 1 ]. ^ 2'
]

{ #category : #tests }
PolicyRulesTest >> testReturnInBraceArray [
	self assertPolicy: 'foo ^ { 1. ^ 2 }' rule: #returnInBraceArray excerpt: '^ 2'.
	self assertPolicy: 'foo ^ { ^ 2 }' rule: #returnInBraceArray excerpt: '^ 2'.
	self assertPolicy: 'foo ^ [ { 1. ^ 2 } ]' rule: #returnInBraceArray excerpt: '^ 2'
]

{ #category : #tests }
PolicyRulesTest >> testReservedWordsAsSelectors [
	| rule error |
	rule := #reservedWordSelector.
	self assertPolicy: 'foo ^ self true' rule: rule excerpt: 'self true'.
	self assertPolicy: 'foo ^ self false' rule: rule excerpt: 'self false'.
	self assertPolicy: 'foo ^ 3 nil' rule: rule excerpt: '3 nil'.
	self assertPolicy: 'foo ^ self bar nil' rule: rule excerpt: 'self bar nil'.
	self assertPolicy: 'foo ^ [ self nil ]' rule: rule excerpt: 'self nil'.
	error := self violationIn: 'foo ^ self true'.
	self assert: error problem equals: 'true is a literal, not a selector'.
	self assertAccepted: 'foo ^ self nil: 1 true: 2'
]

{ #category : #tests }
PolicyRulesTest >> testStoresIntoArgumentsAndBindings [
	| rule var error |
	rule := #cannotStoreIntoArgument.
	self assertPolicy: 'foo: a a := 1' rule: rule excerpt: 'a'.
	self assertPolicy: 'foo: a ^ [ a := 1 ]' rule: rule excerpt: 'a'.
	self assertPolicy: 'foo ^ [ :a | a := 1 ]' rule: rule excerpt: 'a'.
	self assertPolicy: 'foo ^ [ :a | [ a := 1 ] ]' rule: rule excerpt: 'a'.
	self assertPolicy: 'foo ^ [ :b | b := 2 ] value: 1' rule: rule excerpt: 'b'.
	self assertPolicy: 'foo ^ [ :b | [ b := 2 ] ] value: 1' rule: rule excerpt: 'b'.
	self assertPolicy: 'foo ^ [ :b :c | c := 2 ] value: 1 value: 2' rule: rule excerpt: 'c'.
	self assertPolicy: 'foo ^ [ :b | b := 2 ] valueWithArguments: #(1)' rule: rule excerpt: 'b'.
	self assertPolicy: 'foo 1 to: 3 do: [ :i | i := 0 ]' rule: rule excerpt: 'i'.
	self assertPolicy: 'foo 1 to: 3 do: [ :i | true ifTrue: [ i := 0 ] ]' rule: rule excerpt: 'i'.
	self assertPolicy: 'foo 3 to: 1 by: -1 do: [ :i | i := 0 ]' rule: rule excerpt: 'i'.
	self assertPolicy: 'foo: k 3 to: 1 by: k do: [ :i | i := 0 ]' rule: rule excerpt: 'i'.
	self assertPolicy: 'foo true ifTrue: [ [ :a | a := 1 ] value: 2 ]' rule: rule excerpt: 'a'.
	error := self violationIn: 'foo: a a := 1'.
	self assert: error problem equals: 'cannot store into argument a: it keeps its value; use a temporary of your own'.
	error := self violationIn: 'foo ^ [ :b | b := 2 ] value: 1'.
	self assert: (error problem includesSubstring: 'argument b') description: error problem.
	error := self violationIn: 'foo 1 to: 3 do: [ :i | i := 0 ]'.
	self assert: (error problem includesSubstring: 'loop variable') description: error problem.
	error := self violationIn: 'foo 3 to: 1 by: -1 do: [ :i | i := 0 ]'.
	self assert: (error problem includesSubstring: 'loop variable') description: error problem.
	"No loop of the compiler's, but a send: the variable is the block's argument."
	{ 'foo: k 3 to: 1 by: k do: [ :i | i := 0 ]'. 'foo super to: 1 by: -1 do: [ :i | i := 0 ]' } do: [ :source |
		error := self violationIn: source.
		self assert: (error problem includesSubstring: 'argument i') description: error problem ].
	self assertAccepted: 'foo super to: 3 by: 1 do: [ :i | self bar: i ]'.
	self assertAccepted: 'foo ^ [ :b | | t | t := b. t ] value: 1'.
	self assertAccepted: 'foo ^ [ :b | | var t | t := b. t := t + 1. t ] value: 1'.
	"A temporary that shadows an argument is a temporary."
	self assertAccepted: 'foo: a ^ [ :x | | a | a := 1 ]'.
	"The assign-once rule of plain temporaries is BindingRules'."
	self assertAccepted: 'foo | x | x := 1. x := 2. ^ x'
]

{ #category : #tests }
PolicyRulesTest >> testStoresIntoReservedWordsFromHandBuiltTrees [
	"The parser never produces these, so the trees are built by hand (as the Rust test does)."
	Scanner reservedWords do: [ :name |
		| length target node error |
		length := name size.
		target := VariableNode name: name start: 4 end: 4 + length.
		node := MethodNode
			selector: #foo
			arguments: #()
			pragmas: #()
			body: (SequenceNode temporaries: #()
				statements: (Array with: (AssignmentNode variable: target value: (LiteralNode kind: #nil value: nil start: 10 end: 13) start: 4 end: 13))
				start: 4 end: 13)
			comments: #()
			source: 'foo ' , name asString , ' := nil'
			start: 0 end: 13.
		error := PolicyRules violationIn: node.
		self assert: error notNil description: name asString.
		self assert: error rule equals: #cannotStoreIntoReservedWord.
		self assert: (Array with: error start with: error end) equals: (Array with: 4 with: 4 + length).
		self assert: error problem equals: 'cannot store into ' , name asString ].
	[ :node |
		| error |
		error := PolicyRules violationIn: node.
		self assert: error rule equals: #cannotStoreIntoReservedWord.
		self assert: error problem equals: 'self cannot be declared as a variable' ]
		value: (MethodNode
			selector: #foo:
			arguments: (Array with: (VariableNode name: #self start: 5 end: 9))
			pragmas: #()
			body: (SequenceNode temporaries: #() statements: #() start: 9 end: 9)
			comments: #()
			source: 'foo: self'
			start: 0 end: 9)
]

{ #category : #tests }
PolicyRulesTest >> testNumberedPrimitives [
	| error |
	self assertPolicy: 'foo <primitive: 60> ^ nil' rule: #numberedPrimitive excerpt: '<primitive: 60>'.
	self assertPolicy: 'foo <primitive: 117 error: ec> ^ nil' rule: #numberedPrimitive excerpt: '<primitive: 117 error: ec>'.
	error := self violationIn: 'foo <primitive: 60> ^ nil'.
	self assert: error problem equals: 'primitive 60 is numbered; ManyTalk primitives are named (<primitive: #name module: #Module>)'.
	self assertAccepted: 'foo <primitive: #integerArithmetic> ^ nil'.
	self assertAccepted: 'foo <primitive: ''name'' module: ''m'' error: ec> ^ ec'
]

{ #category : #tests }
PolicyRulesTest >> testSuperMustBeAReceiver [
	| rule error |
	rule := #superAsValue.
	self assertPolicy: 'foo ^ super' rule: rule excerpt: 'super'.
	self assertPolicy: 'foo | t | t := super. ^ t' rule: rule excerpt: 'super'.
	self assertPolicy: 'foo ^ [ super ]' rule: rule excerpt: 'super'.
	self assertPolicy: 'foo ^ self bar: super' rule: rule excerpt: 'super'.
	error := self violationIn: 'foo ^ super'.
	self assert: error problem equals: 'super can only be the receiver of a message; write self for the object'.
	self assertAccepted: 'foo ^ super bar: 1; baz'.
	self assertAccepted: 'foo ^ super bar'
]

{ #category : #tests }
PolicyRulesTest >> testTheFirstViolationInCompilationOrderWins [
	"The pragmas before the body, a sequence's returns before its statements, a selector before
	its receiver (Compiler::check_selector), a literal block that is sent value: before the argument."
	self assertPolicy: 'foo <primitive: 60> ^ 1. 2' rule: #numberedPrimitive excerpt: '<primitive: 60>'.
	self assertPolicy: 'foo ^ 1. self true' rule: #statementAfterReturn excerpt: 'self true'.
	self assertPolicy: 'foo ^ (self bar: super) true' rule: #reservedWordSelector excerpt: '(self bar: super) true'.
	self assertPolicy: 'foo ^ [ :b | b := 1 ] value: super' rule: #cannotStoreIntoArgument excerpt: 'b'.
	self assertPolicy: 'foo: a ^ { a := 1. ^ 2 }' rule: #returnInBraceArray excerpt: '^ 2'
]

{ #category : #tests }
PolicyRulesTest >> testMessagesCarryLineAndColumn [
	| source error |
	source := 'foo' , (String withAll: { Character lf. Character tab }) , '^ 1.' , (String withAll: { Character lf. Character tab }) , 'self bar'.
	error := self violationIn: source.
	self assert: error messageText equals: '3:2: statement after ^ is unreachable: ^ ends the method; remove the statement or the ^'.
	self assert: (Array with: error line with: error column) equals: #(3 2) asArray.
	self assert: (Array with: error start with: error end) equals: #(11 19) asArray.
	self assert: error isBindingRule not.
	self assert: (PolicyError syntaxPolicyRules includes: error rule).
	self assert: PolicyError bindingRules size equals: 6.
	self assert: (PolicyRules check: (Parser parseMethod: 'foo ^ self bar')) isMethodNode.
	self should: [ PolicyRules check: (Parser parseMethod: 'foo ^ super') ] raise: PolicyError.
	self should: [ PolicyRules check: (Parser parseMethod: 'foo ^ super') ] raise: CompileError
]
