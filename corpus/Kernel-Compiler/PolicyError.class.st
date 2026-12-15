"I am a violation of the ManyTalk policy (kind #policy), the mirror of
CompileErrorKind::Policy(PolicyRule): a construction the permissive parser accepts and ManyTalk
rejects (ADR-004, Consequences), named by rule — the Symbol of the PolicyRule variant: slice
WS-B6.1's PolicyRules signals #statementAfterReturn, #returnInBraceArray, #reservedWordSelector,
#cannotStoreIntoArgument, #cannotStoreIntoReservedWord, #numberedPrimitive and #superAsValue,
slice WS-B6.2's BindingRules the six rules of ADR-012 §2, #reassignedBinding,
#assignmentInsideBlock, #assignmentInExpression, #useBeforeAssignment, #captureBeforeAssignment and
#unassignedBinding, slice WS-B6.3's CodeGenerator #storeIntoDynamicBinding, a store into a
class-side name declared dynamic (ADR-021 F.1), and slice WS-K93's CodeGenerator
#identityDefinition, a method == or ~~ in a class other than Object (the administrator's decision
D190: identity is the runtime's). My problem is the Rust compiler's message for the same source,
word for word (the fixpoint of ADR-021 B.4 compares rejections too)."
Class {
	#name : #PolicyError,
	#superclass : #CompileError,
	#instVars : [ 'rule' ],
	#escapeSchema : { #tag : #PolicyError, #delivery : #typed, #fields : { #messageText : #immutableText, #kind : #completedValue, #problem : #immutableText, #start : #completedValue, #end : #completedValue, #line : #completedValue, #column : #completedValue, #rule : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
PolicyError class >> rule: aSymbol problem: aString start: aStart end: anEnd in: aSource [
	"An unsignalled violation of the rule aSymbol about the bytes aStart..anEnd of aSource; the
	caller sends signal."
	^ (self kind: #policy problem: aString start: aStart end: anEnd in: aSource) setRule: aSymbol
]

{ #category : #constants }
PolicyError class >> bindingRules [
	"The rules of the enforced immutable-binding form (ADR-012 §2; PolicyRule::BINDING_RULES),
	which slice WS-B6.2's BindingRules signals."
	^ #(#reassignedBinding #assignmentInsideBlock #assignmentInExpression #useBeforeAssignment #captureBeforeAssignment #unassignedBinding)
]

{ #category : #constants }
PolicyError class >> syntaxPolicyRules [
	"The rules of ADR-004's policy on the permissive grammar, which PolicyRules signals."
	^ #(#statementAfterReturn #returnInBraceArray #reservedWordSelector #cannotStoreIntoArgument #cannotStoreIntoReservedWord #numberedPrimitive #superAsValue)
]

{ #category : #constants }
PolicyError class >> definitionRules [
	"The rule of a method's selector in its class, which CodeGenerator signals (it knows the class;
	PolicyRules does not): == or ~~ defined outside Object (PolicyRule::IdentityDefinition, the
	administrator's decision D190)."
	^ #(#identityDefinition)
]

{ #category : #constants }
PolicyError class >> formRules [
	"The rule of the class-side forms (ADR-021 F.1), which CodeGenerator signals: a store into a
	dynamic binding (PolicyRule::StoreIntoDynamicBinding)."
	^ #(#storeIntoDynamicBinding)
]

{ #category : #initialization }
PolicyError >> setRule: aSymbol [
	rule := aSymbol
]

{ #category : #accessing }
PolicyError >> rule [
	"The violated rule, as a Symbol named after the PolicyRule variant."
	^ rule
]

{ #category : #testing }
PolicyError >> isBindingRule [
	"Whether the rule is one of ADR-012 §2's (PolicyRule::is_binding_rule)."
	^ self class bindingRules includes: rule
]
