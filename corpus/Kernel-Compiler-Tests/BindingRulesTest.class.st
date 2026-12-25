"BindingRules against the tests of mt_compiler::bindings (ADR-012 §2; ADR-021 B.1, B.6; slice
WS-B6.2): every case the Rust tests assert — the three rules of plain temporaries, chained
assignments, block temporaries as scopes of their own with shadowing, var cells and initialised
bindings, the #classic policy and the primitive's error variable, the violations in source order
with the fix in their messages, doits — with the verdict the Rust analysis gives under #immutable
and, for each, the verdict under #classic, where every plain temporary is a cell and initialised
bindings keep their rules (one branch, B.6). A verdict is #bound, #cell or #initialised, a
violation the rule's Symbol."
Class {
	#name : #BindingRulesTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
BindingRulesTest >> analyse: aString policy: aPolicy [
	^ BindingRules analyse: (Parser parseMethod: aString) policy: aPolicy
]

{ #category : #helpers }
BindingRulesTest >> verdicts: aString policy: aPolicy [
	"#(name verdictOrRule) per declared temporary, in declaration order, as an array literal."
	^ ((self analyse: aString policy: aPolicy) reports collect: [ :each |
		{ each name. each isViolation ifTrue: [ each violation rule ] ifFalse: [ each verdict ] } asLiteralArray ]) asLiteralArray
]

{ #category : #helpers }
BindingRulesTest >> one: aString policy: aPolicy [
	| verdicts |
	verdicts := self verdicts: aString policy: aPolicy.
	self assert: verdicts size = 1 description: aString.
	^ (verdicts at: 1) at: 2
]

{ #category : #helpers }
BindingRulesTest >> assert: aString is: aVerdict classic: aClassicVerdict [
	"The one temporary's verdict under #immutable and under #classic."
	self assert: (self one: aString policy: #immutable) equals: aVerdict.
	self assert: (self one: aString policy: #classic) equals: aClassicVerdict
]

{ #category : #helpers }
BindingRulesTest >> assert: aString verdicts: anArray classic: aClassicArray [
	self assert: (self verdicts: aString policy: #immutable) equals: anArray.
	self assert: (self verdicts: aString policy: #classic) equals: aClassicArray
]

{ #category : #tests }
BindingRulesTest >> testPlainTemporariesFollowTheThreeRules [
	"bindings.rs plain_temporaries_follow_the_three_rules; under #classic each is a cell."
	self assert: 'foo | x | x := 3. ^ x' is: #bound classic: #cell.
	self assert: 'foo | x | self bar. x := 3. ^ [ x ]' is: #bound classic: #cell.
	self assert: 'foo | x | x := 3. x := 4. ^ x' is: #reassignedBinding classic: #cell.
	self assert: 'foo | x | x := 3. x := x + 1' is: #reassignedBinding classic: #cell.
	self assert: 'foo | x | true ifTrue: [ x := 3 ]. ^ x' is: #assignmentInsideBlock classic: #cell.
	self assert: 'foo | x | #(1) do: [ :e | x := e ]. ^ x' is: #assignmentInsideBlock classic: #cell.
	self assert: 'foo | x | 1 to: 3 do: [ :i | x := i ]. ^ x' is: #assignmentInsideBlock classic: #cell.
	self assert: 'foo | x | [ :a | x := a ] value: 1. ^ x' is: #assignmentInsideBlock classic: #cell.
	self assert: 'foo | x | ^ x := 3' is: #assignmentInExpression classic: #cell.
	self assert: 'foo | x | (x := self bar) isNil ifTrue: [ ^ 1 ]. ^ x' is: #assignmentInExpression classic: #cell.
	self assert: 'foo | x | self bar: (x := 3). ^ x' is: #assignmentInExpression classic: #cell.
	self assert: 'foo | x | ^ { x := 3 }' is: #assignmentInExpression classic: #cell.
	self assert: 'foo | x | x := x' is: #useBeforeAssignment classic: #cell.
	self assert: 'foo | x | self bar: x. x := 3' is: #useBeforeAssignment classic: #cell.
	self assert: 'foo | x | x := [ x ]. ^ x' is: #captureBeforeAssignment classic: #cell.
	self assert: 'foo | x b | b := [ x ]. x := 3. ^ b'
		verdicts: #(#(#x #captureBeforeAssignment) #(#b #bound))
		classic: #(#(#x #cell) #(#b #cell)).
	self assert: 'foo | x | true ifTrue: [ self bar: x ]. x := 3' is: #captureBeforeAssignment classic: #cell.
	self assert: 'foo | x | ^ x' is: #unassignedBinding classic: #cell.
	self assert: 'foo | x | ^ 1' is: #unassignedBinding classic: #cell
]

{ #category : #tests }
BindingRulesTest >> testChainedAssignmentsBindTheOuterTargetOnly [
	"bindings.rs chained_assignments_bind_the_outer_target_only."
	self assert: 'foo | a b | a := b := 3. ^ a'
		verdicts: #(#(#a #bound) #(#b #assignmentInExpression))
		classic: #(#(#a #cell) #(#b #cell))
]

{ #category : #tests }
BindingRulesTest >> testBlockTemporariesAreScopesOfTheirOwn [
	"bindings.rs block_temporaries_are_scopes_of_their_own: a block's own temporary is bound by a
	statement of the block, once per activation, inlined or not; the value of a final assignment
	statement is the bound value; an inner declaration hides an outer one."
	self assert: 'foo ^ [ :a | | t | t := a + 1. t ]' is: #bound classic: #cell.
	self assert: 'foo 1 to: 3 do: [ :i | | t | t := i. self bar: t ]' is: #bound classic: #cell.
	self assert: 'foo ^ true ifTrue: [ | t | t := 1. t ]' is: #bound classic: #cell.
	self assert: 'foo ^ [ | t | t := 1 ]' is: #bound classic: #cell.
	self assert: 'foo ^ [ :a | | t | a > 0 ifTrue: [ t := a ]. t ]' is: #assignmentInsideBlock classic: #cell.
	self assert: 'foo | x | x := 1. ^ [ :x | x ]'
		verdicts: #(#(#x #bound))
		classic: #(#(#x #cell)).
	self assert: 'foo | x | x := 1. ^ [ | x | x := 2. x ]'
		verdicts: #(#(#x #bound) #(#x #bound))
		classic: #(#(#x #cell) #(#x #cell))
]

{ #category : #tests }
BindingRulesTest >> testVarCellsAndInitialisedBindings [
	"bindings.rs var_cells_and_initialised_bindings: a var temporary is a cell under both
	policies, an initialised binding keeps its rules under both; a plain temporary read in an
	initialiser is read before its statement (a cell under #classic)."
	self assert: 'foo | var x | x := 1. x := 2. ^ [ x := 3 ]' is: #cell classic: #cell.
	self assert: 'foo | var x | ^ x' is: #cell classic: #cell.
	self assert: 'foo | x := 3 | ^ x' is: #initialised classic: #initialised.
	self assert: 'foo | x := 3 | x := 4. ^ x' is: #reassignedBinding classic: #reassignedBinding.
	self assert: 'foo | x := 3 | ^ [ x := 4 ]' is: #assignmentInsideBlock classic: #assignmentInsideBlock.
	self assert: 'foo | x := x | ^ x' is: #useBeforeAssignment classic: #useBeforeAssignment.
	self assert: 'foo | a := 1 b := (a + 1) | ^ b'
		verdicts: #(#(#a #initialised) #(#b #initialised))
		classic: #(#(#a #initialised) #(#b #initialised)).
	self assert: 'foo | a := b b := 1 | ^ a'
		verdicts: #(#(#a #initialised) #(#b #useBeforeAssignment))
		classic: #(#(#a #initialised) #(#b #useBeforeAssignment)).
	self assert: 'foo | f := [ b ] b := 1 | ^ f'
		verdicts: #(#(#f #initialised) #(#b #captureBeforeAssignment))
		classic: #(#(#f #initialised) #(#b #captureBeforeAssignment)).
	self assert: 'foo | a b := a | a := 1. ^ b'
		verdicts: #(#(#a #useBeforeAssignment) #(#b #initialised))
		classic: #(#(#a #cell) #(#b #initialised))
]

{ #category : #tests }
BindingRulesTest >> testClassicPolicyAndErrorVariablesMakeCells [
	"bindings.rs classic_policy_and_error_variables_make_cells."
	| var analysis |
	analysis := self analyse: 'foo | x y := 1 | x := 1. x := 2. ^ y' policy: #classic.
	self assert: (analysis reports at: 1) verdict equals: #cell.
	self assert: (analysis reports at: 2) verdict equals: #initialised.
	self assert: analysis firstViolation isNil.
	analysis := self analyse: 'foo | y := 1 | y := 2' policy: #classic.
	self assert: analysis firstViolation rule equals: #reassignedBinding.
	self assert: 'foo | ec | <primitive: #p error: ec> ^ ec' is: #cell classic: #cell.
	self assert: (BindingRules primitiveErrorVariableOf: (Parser parseMethod: 'foo <primitive: #p module: #M error: ec> ^ ec') pragmas) equals: #ec.
	self assert: (BindingRules primitiveErrorVariableOf: (Parser parseMethod: 'foo <primitive: #p> ^ 1') pragmas) isNil.
	self assert: BindingRules policies equals: #(#immutable #classic).
	self should: [ self analyse: 'foo ^ 1' policy: #mutable ] raise: Error
]

{ #category : #tests }
BindingRulesTest >> testViolationsAreReportedInSourceOrderWithTheFix [
	"bindings.rs violations_are_reported_in_source_order_with_the_fix."
	| var source analysis violations first var violation |
	source := 'foo | a b | b := 1. b := 2. a := 1. a := 2. ^ a'.
	analysis := self analyse: source policy: #immutable.
	violations := analysis violations.
	self assert: violations size equals: 2.
	self assert: ((violations at: 1) excerptIn: source) equals: 'b := 2'.
	self assert: ((violations at: 2) excerptIn: source) equals: 'a := 2'.
	first := analysis firstViolation.
	self assert: first rule equals: #reassignedBinding.
	self assert: first isPolicy.
	self assert: first isBindingRule.
	self assert: (first problem includesSubstring: 'declare `| var b |`').
	self assert: first messageText equals: '1:21: `b` is assigned more than once, but a plain temporary is an assign-once binding (ADR-012 §2): declare `| var b |` for a mutable cell'.
	self assert: (self analyse: source policy: #classic) violations isEmpty.
	source := 'foo | x | ^ 1'.
	violation := (self analyse: source policy: #immutable) firstViolation.
	self assert: (violation excerptIn: source) equals: 'x'.
	self assert: (violation problem includesSubstring: '| var x |').
	source := 'foo | x := self foo | ^ x'.
	violation := (self analyse: source policy: #immutable) firstViolation.
	self assert: violation rule equals: #unassignedBinding.
	self assert: (violation problem includesSubstring: 'write `| x := (self foo) |`').
	self assert: (self analyse: source policy: #classic) firstViolation isNil.
	PolicyError bindingRules do: [ :rule |
		self assert: (PolicyError rule: rule problem: 'p' start: 0 end: 1 in: 'x') isBindingRule ].
	self deny: (PolicyError rule: #superAsValue problem: 'p' start: 0 end: 1 in: 'x') isBindingRule
]

{ #category : #tests }
BindingRulesTest >> testDoitsAreAnalysedLikeMethods [
	"bindings.rs doits_are_analysed_like_methods: a doit's temporaries follow the same rules; the
	verdict of a declaration is found by its node, and a node the analysis never saw has none."
	| doit var analysis stranger |
	doit := Parser parseDoIt: '| a var b | a := 3. b := a. b := b + 1. b'.
	analysis := BindingRules analyse: doit policy: #immutable.
	self assert: (analysis reports at: 1) isBinding.
	self assert: (analysis reports at: 2) verdict equals: #cell.
	self assert: analysis firstViolation isNil.
	self assert: (analysis reports at: 1) read.
	self assert: (analysis verdictOf: doit temporaries first) equals: #bound.
	self assert: (analysis isBinding: doit temporaries first).
	self assert: (analysis isBoundByStatement: doit temporaries first).
	self deny: (analysis isBinding: (doit temporaries at: 2)).
	self assert: analysis hasBindings.
	stranger := (Parser parseDoIt: '                    | q | q := 1. q') temporaries first.
	self assert: (analysis verdictOf: stranger) isNil.
	analysis := BindingRules analyse: doit policy: #classic.
	self assert: ((analysis reports collect: [ :each | each verdict ]) asArray) equals: #(#cell #cell) asArray.
	self deny: analysis hasBindings
]
