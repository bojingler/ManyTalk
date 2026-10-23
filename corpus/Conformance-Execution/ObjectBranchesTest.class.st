"Conformance test of the two roots of Object (spec §1: ""Object is abstract. Its only direct
subclasses are ValueObject and IdentityObject. Ordinary subclass creation and reflective
modification must preserve this division. Every application-visible object belongs to exactly one
branch.""; ADR-021 F.7; row R-1-01, a hand-selected R- row of stage 1). The first leg,
testObjectHasExactlyTheTwoRoots, asserts in the image that Object subclasses answers exactly
ValueObject and IdentityObject and that every other class of the image inherits from exactly one of
them — slice C8.0 re-parented the 42 classes that were direct subclasses of Object (ADR-021
Appendix A), and the boot planner refuses a third root from WS-B7.1 on. The second leg,
testDefiningAClassUnderObjectIsRefusedBeforeEffect — classDefine with Object as the superclass
refused before effect (ADR-021 C.3) — skips until WS-A11.1 builds the primitive and completes it
here; the row stays planned until then."
Class {
	#name : #ObjectBranchesTest,
	#superclass : #TestCase,
	#category : 'Conformance-Execution'
}

{ #category : #tests }
ObjectBranchesTest >> testObjectHasExactlyTheTwoRoots [
	<conforms: 'R-1-01'>
	| roots |
	roots := Object subclasses.
	self assert: roots size equals: 2.
	self assert: (roots includes: ValueObject).
	self assert: (roots includes: IdentityObject).
	self assert: ValueObject superclass == Object.
	self assert: IdentityObject superclass == Object.
	self assert: Object superclass isNil.
	"Every application-visible object belongs to exactly one branch (§1): every class of the
	image but Object and the two roots inherits from exactly one of the roots."
	Smalltalk allClasses do: [ :each |
		(each == Object or: [ roots includes: each ]) ifFalse: [
			self
				assert: ((each inheritsFrom: ValueObject) or: [ each inheritsFrom: IdentityObject ])
				description: each name asString, ' is a subclass of neither ValueObject nor IdentityObject'.
			self
				deny: ((each inheritsFrom: ValueObject) and: [ each inheritsFrom: IdentityObject ])
				description: each name asString, ' is a subclass of both roots' ] ]
]

{ #category : #tests }
ObjectBranchesTest >> testDefiningAClassUnderObjectIsRefusedBeforeEffect [
	<conforms: 'R-1-01'>
	"The second leg of R-1-01 (ADR-021 F.7 item 2, C.3): a class definition at run time that names
	Object as its superclass is refused before effect — no class, no binding, Object subclasses
	unchanged — the refusal naming §1's rule. classDefine is an always-failing placeholder until
	WS-A11.1 builds it (slice M7.0); A11.1 completes this test."
	self skip: 'needs WS-A11.1 (ADR-021 C.3): classDefine refusing Object as the superclass before effect'
]
