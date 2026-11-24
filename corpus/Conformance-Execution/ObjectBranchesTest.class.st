"Conformance test of the roots of Object (spec §1: ""Object is abstract. Its only direct
subclasses are ValueObject and IdentityObject. Ordinary subclass creation and reflective
modification must preserve this division. Every application-visible object belongs to exactly one
branch.""; ADR-021 F.7; row R-1-01, a hand-selected R- row of stage 1). On the branch TESSERA the
roots are three (ADR-T01 B.1, the decision T10; slice tessera-hood-standin): RemoteObject is the
third, its instances identity objects physically and remote objects by the hierarchy, and §1's
wording for it is the administrator's. The first leg, testObjectHasExactlyTheThreeRoots, asserts
in the image that Object subclasses answers exactly ValueObject, IdentityObject and RemoteObject
and that every other class of the image inherits from exactly one of them — slice C8.0 re-parented
the 42 classes that were direct subclasses of Object (ADR-021 Appendix A), and the boot planner
refuses another root from WS-B7.1 on and a second class without a superclass beside Object from
WS-K10 on (ADR-022's notes of slice K10). The second leg,
testDefiningAClassUnderObjectIsRefusedBeforeEffect, asserts that a class definition at run time
which names Object as its superclass — Behavior primDefine:, the classDefine primitive slice
WS-A11.1 built (ADR-021 C.3) — is refused before effect for every kind of class: no class, no
binding, Object subclasses unchanged, the refusal an InvalidDeclaration naming §1's rule."
Class {
	#name : #ObjectBranchesTest,
	#superclass : #TestCase,
	#category : 'Conformance-Execution'
}

{ #category : #tests }
ObjectBranchesTest >> testObjectHasExactlyTheThreeRoots [
	<conforms: 'R-1-01'>
	| roots |
	roots := Object subclasses.
	self assert: roots size equals: 3.
	self assert: (roots includes: ValueObject).
	self assert: (roots includes: IdentityObject).
	self assert: (roots includes: RemoteObject).
	self assert: ValueObject superclass == Object.
	self assert: IdentityObject superclass == Object.
	self assert: RemoteObject superclass == Object.
	self assert: Object superclass isNil.
	"Every application-visible object belongs to exactly one branch (§1): every class of the
	image but Object and the roots inherits from exactly one of the roots."
	Smalltalk allClasses do: [ :each |
		(each == Object or: [ roots includes: each ]) ifFalse: [
			self
				assert: (roots select: [ :root | each inheritsFrom: root ]) size = 1
				description: each name asString, ' is a subclass of none of the roots or of several' ] ]
]

{ #category : #tests }
ObjectBranchesTest >> testDefiningAClassUnderObjectIsRefusedBeforeEffect [
	<conforms: 'R-1-01'>
	"The second leg of R-1-01 (ADR-021 F.7 item 2, C.3; slice WS-A11.1): a class definition at run
	time that names Object as its superclass — by name or by the class object, as an identity, a
	value or an abstract value class — is refused before effect with InvalidDeclaration naming §1's
	rule: no class is listed, the name stays unbound and Object subclasses is unchanged."
	| name rootsBefore classesBefore refusal |
	name := ('UnderObject' , (Array new: 1) identityHash printString , 'x') asSymbol.
	rootsBefore := Object subclasses.
	classesBefore := Smalltalk allClasses size.
	refusal := [ Behavior primDefine: { #name -> name. #superclass -> #Object. #instVars -> #(#a) }. nil ]
		on: InvalidDeclaration
		do: [ :e | e return: e messageText ].
	self assert: refusal notNil description: 'a class under Object was defined'.
	self assert: (refusal includesSubstring: 'three direct subclasses').
	self assert: (refusal includesSubstring: 'ValueObject').
	self assert: (refusal includesSubstring: 'IdentityObject').
	self assert: (refusal includesSubstring: 'RemoteObject').
	self should: [ Behavior primDefine: { #name -> name. #superclass -> Object } ] raise: InvalidDeclaration.
	self should: [ Behavior primDefine: { #name -> name. #superclass -> #Object. #kind -> #value. #fields -> #(#a) } ] raise: InvalidDeclaration.
	self should: [ Behavior primDefine: { #name -> name. #superclass -> #Object. #kind -> #abstract } ] raise: InvalidDeclaration.
	self assert: rootsBefore equals: Object subclasses.
	self assert: 3 equals: Object subclasses size.
	self deny: (Smalltalk includesKey: name).
	self assert: (Smalltalk classNamed: name) isNil.
	self assert: classesBefore equals: Smalltalk allClasses size.
	self deny: (Smalltalk allClasses anySatisfy: [ :each | each name == name ])
]
