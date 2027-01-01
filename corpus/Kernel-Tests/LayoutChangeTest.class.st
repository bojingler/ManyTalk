"Tests of Behavior privateReshape: and primReshape: (§28.3, 'Layout modification of identity classes';
ADR-021's amendment): what one change may carry beside the layout, that it is made whole or not at
all, and what refuses it. What the instances of a changed class see is ConformanceLayoutChangeTest's.

A method that comes with a change is compiled for the class as it will be. These tests compile it in
a twin: a class of the same name and of the later definition, which no name is bound to."
Class {
	#name : #LayoutChangeTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
LayoutChangeTest >> freshName: aString [
	"A class name of this run's own."
	^ (aString , (Array new: 1) identityHash printString) asSymbol
]

{ #category : #support }
LayoutChangeTest >> define: aName instVars: names classVars: classVars [
	"Of a package of its own: the layouts of the kernel's packages don't change, and this one's name
	says that it is one of them."
	^ Behavior primDefine: {
		#name -> aName.
		#superclass -> #IdentityObject.
		#instVars -> names.
		#classVars -> classVars.
		#category -> #'Layout-Changes'.
		#package -> #'Layout-Changes' }
]

{ #category : #support }
LayoutChangeTest >> method: aSource for: aBehavior compiledIn: aTwin [
	"An entry of #methods."
	^ { aBehavior. (MethodCompiler modelFor: aSource in: aTwin). aSource. #accessing }
]

{ #category : #tests }
LayoutChangeTest >> testMethodsAndHeaderComeWithTheLayout [
	"One event and one advance of the epoch: the variable, a method of each side that uses it or a class
	variable that the same change adds, comment, category and class variables, an added local one with the
	generated method of the class side."
	| name class twin instance before answer |
	name := self freshName: 'LayoutWhole'.
	class := self define: name instVars: #(#alpha) classVars: #(#Limit).
	twin := self define: name instVars: #(#alpha #beta) classVars: #(#Limit #Added 'var Counter' 'local Cache := 7').
	instance := class new instVarNamed: #alpha put: 1; yourself.
	before := RuntimeDiagnostics codeModificationEpoch.
	answer := Behavior primReshape: {
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#classes -> { { class. #(#alpha #beta) } }.
		#update -> { { class. {
			#comment -> 'with beta'.
			#category -> #'Layout-Changed'.
			#classVars -> { { #Added. nil. 5 }. 'var Counter'. 'local Cache := 7' } } } }.
		#methods -> {
			self method: 'sum ^ alpha + Added' for: class compiledIn: twin.
			self method: 'beta: anObject beta := anObject. Counter := anObject' for: class compiledIn: twin.
			self method: 'beta ^ beta' for: class compiledIn: twin.
			self method: 'counter ^ Counter + Cache' for: class class compiledIn: twin class } }.
	self assert: before + 1 equals: RuntimeDiagnostics codeModificationEpoch.
	self assert: RuntimeDiagnostics codeModificationEpoch equals: RuntimeDiagnostics layoutEpoch.
	self assert: 1 equals: ((answer at: 1) at: 2).
	self assert: nil equals: (instance perform: #beta).
	self assert: 6 equals: (instance perform: #sum).
	instance perform: #beta: with: 3.
	self assert: 3 equals: (instance perform: #beta).
	self assert: 10 equals: (class perform: #counter).
	self assert: 'with beta' equals: class comment.
	self assert: #'Layout-Changed' equals: class category.
	self assert: #'Layout-Changes' equals: class package.
	self assert: 5 equals: (class classVarNamed: 'Added').
	self assert: (((class classVariableBindingAt: #Cache) at: 2) isKindOf: ProcessLocal).
	self assert: (class class includesSelector: #initializeDeclaredBindings).
	self assert: 'sum ^ alpha + Added' equals: (class >> #sum) sourceCode
]

{ #category : #tests }
LayoutChangeTest >> testARefusedPartRefusesTheWhole [
	"Whatever part is refused, and a check of a change that nothing refuses: no variable, no method, no
	class variable and no comment is there afterwards, and no epoch has moved."
	| name class twin whole try epoch |
	name := self freshName: 'LayoutRefused'.
	class := self define: name instVars: #(#alpha) classVars: #(#Limit).
	twin := self define: name instVars: #(#alpha #beta #gamma) classVars: #(#Limit).
	epoch := RuntimeDiagnostics layoutEpoch.
	whole := [ :names :update :source :extra |
		{ #layoutEpoch -> epoch.
		#classes -> { { class. names } }.
		#update -> { { class. update } }.
		#methods -> { self method: source for: class compiledIn: twin } } , extra ].
	try := [ :change |
		| before answer |
		before := RuntimeDiagnostics codeModificationEpoch.
		answer := [ Behavior primReshape: change. #ok ] on: Error do: [ :e | e return: e class name asSymbol ].
		self assert: before equals: RuntimeDiagnostics codeModificationEpoch.
		self assert: 1 equals: class instSize.
		self assert: class comment ~= 'changed'.
		self deny: (class includesSelector: #beta).
		self deny: (class classVariableNames anySatisfy: [ :each | each asSymbol == #Added ]).
		answer ].
	self assert: #ok equals: (try value: (whole value: #(#alpha #beta) value: { #comment -> 'changed'. #classVars -> #(#Added) } value: 'beta ^ beta' value: { #check -> true })).
	"The name that the class has already, a header that no update changes, a class twice, a method of another layout."
	self assert: #InvalidDeclaration equals: (try value: (whole value: #(#alpha #beta) value: { #comment -> 'changed'. #classVars -> #(#Limit) } value: 'beta ^ beta' value: #())).
	self assert: #InvalidDeclaration equals: (try value: (whole value: #(#alpha #beta) value: { #comment -> 'changed'. #name -> #Other } value: 'beta ^ beta' value: #())).
	self assert: #InvalidDeclaration equals: (try value: (whole value: #(#alpha #beta) value: { #comment -> 'changed' } value: 'beta ^ beta' value: { #update -> { { class. #() }. { class. #() } } })).
	self assert: #BoundaryViolation equals: (try value: (whole value: #(#alpha #beta) value: { #comment -> 'changed'. #classVars -> { { #Added. nil. OrderedCollection new } } } value: 'beta ^ beta' value: #())).
	self assert: #CompilationError equals: (try value: (whole value: #(#alpha #beta) value: { #comment -> 'changed' } value: 'beta ^ gamma' value: #())).
	self assert: #InvalidDeclaration equals: (try value: (whole value: #(#alpha #alpha) value: { #comment -> 'changed' } value: 'beta ^ beta' value: #())).
	"And the same without what was refused."
	Behavior primReshape: (whole value: #(#alpha #beta) value: { #comment -> 'changed'. #classVars -> #(#Added) } value: 'beta ^ beta' value: #()).
	self assert: 2 equals: class instSize.
	self assert: 'changed' equals: class comment.
	self assert: nil equals: (class new perform: #beta).
	"The layout has changed since epoch was read."
	self should: [ Behavior primReshape: { #layoutEpoch -> epoch. #classes -> { { class. #(#alpha #beta #gamma) } } } ] raise: CodeChangeConflict.
	self assert: 2 equals: class instSize
]

{ #category : #tests }
LayoutChangeTest >> testEachClassAndMethodIsAnnouncedWithWhatChanged [
	"A class with new variables, one whose header alone changes, one with both, and a method of a class
	that changes in nothing else: each record says that and no more. Together they are one advance."
	| one two three queue records before names |
	one := self define: (self freshName: 'LayoutWithVariable') instVars: #() classVars: #().
	two := self define: (self freshName: 'LayoutWithHeader') instVars: #() classVars: #().
	three := self define: (self freshName: 'LayoutWithMethod') instVars: #() classVars: #().
	three addSelector: #old withMethod: (Compiler compile: 'old ^ 1' in: three classified: #accessing).
	names := { one name asSymbol. two name asSymbol. three name asSymbol }.
	queue := SharedQueue new: 64.
	SystemChangeNotifier flush.
	before := RuntimeDiagnostics codeModificationEpoch.
	SystemChangeNotifier subscribe: queue reference.
	[ Behavior primReshape: {
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#classes -> { { one. #(#alpha) } }.
		#update -> { { one. { #comment -> 'both' } }. { two. { #classVars -> #(#Added). #comment -> 'alone' } } }.
		#methods -> { self method: 'old ^ 2' for: three compiledIn: three. self method: 'new ^ 3' for: three class compiledIn: three class } }.
	SystemChangeNotifier flush ] ensure: [ SystemChangeNotifier unsubscribe: queue reference ].
	records := OrderedCollection new.
	[ queue isEmpty ] whileFalse: [
		| change |
		change := queue next.
		(names includes: change className) ifTrue: [ records add: change ] ].
	self
		assert: {
			{ #classChanged. names at: 1. nil. #(#instanceVariables #comment) asArray. before. 1 }.
			{ #classChanged. names at: 2. nil. #(#classVariables #comment) asArray. before + 1. 0 }.
			{ #methodChanged. names at: 3. #old. nil. before + 1. 0 }.
			{ #methodAdded. names at: 3. #new. nil. before + 1. 0 } }
		equals: (records collect: [ :each |
			{ each kind. each className. each selector. each properties ifNotNil: [ :some | some asArray ]. each since. each advances } ]) asArray.
	self assert: { #instance. #class. 'old ^ 1' } equals: { (records at: 3) side. (records at: 4) side. (records at: 3) previousSourceText }
]

{ #category : #tests }
LayoutChangeTest >> testTheAnnouncementNamesEveryClassOfTheChange [
	"Each class once, in whatever part it stands and on whichever side, in both forms of a pair."
	| one two three named |
	one := self define: (self freshName: 'LayoutOne') instVars: #() classVars: #().
	two := self define: (self freshName: 'LayoutTwo') instVars: #() classVars: #().
	three := self define: (self freshName: 'LayoutThree') instVars: #() classVars: #().
	named := Behavior classesInLayoutChange: {
		#layoutEpoch -> 0.
		{ #classes. { { one. #(#alpha) } } }.
		#update -> { { one. #() }. { two. #() } }.
		#methods -> { { three class. nil. nil. nil }. { three. nil. nil. nil }. #none. {} } }.
	self assert: 3 equals: named size.
	self assert: (named at: 1) == one.
	self assert: (named at: 2) == two.
	self assert: (named at: 3) == three
]

{ #category : #tests }
LayoutChangeTest >> testClassesThatNoNameLeadsToFollow [
	"The class table says which classes lie below. One whose definition was given up, which no name and no
	list of subclasses has, gets the variable as well, and its instances with it; so does one that was
	removed. What only such a class has refuses nothing by its name."
	| name class var abandoned var removed var kept |
	name := self freshName: 'LayoutAbove'.
	class := self define: name instVars: #(#alpha) classVars: #().
	class privateSealDefined.
	class primBind.
	[ abandoned := Behavior primDefine: { #name -> (self freshName: 'LayoutGivenUp'). #superclass -> class }.
	removed := Behavior primDefine: { #name -> (self freshName: 'LayoutRemoved'). #superclass -> class }.
	removed privateSealDefined.
	removed primBind.
	kept := { abandoned. removed } collect: [ :each | each new instVarNamed: #alpha put: each name; yourself ].
	Smalltalk removeKey: removed name.
	self deny: (class allSubclasses includes: abandoned).
	self assert: 3 equals: (Behavior primReshape: {
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#classes -> { { class. #(#alpha #beta) } } }) size.
	kept do: [ :each |
		self assert: 2 equals: each class instSize.
		self assert: each class name equals: (each instVarNamed: #alpha).
		self assert: nil equals: (each instVarNamed: #beta).
		self assert: #new equals: (each instVarNamed: #beta put: #new; instVarNamed: #beta) ] ]
		ensure: [ Smalltalk removeKey: name ]
]

{ #category : #tests }
LayoutChangeTest >> testWhatNoLayoutChanges [
	"Classes that refuse every change, each with a text that says why; and today every change that moves a
	variable, or that a class below with variables of its own would have to follow."
	| class below refusal |
	refusal := [ :each :names |
		[ Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { each. names } }. #check -> true }. 'none' ]
			on: InvalidDeclaration
			do: [ :e | e return: e messageText ] ].
	class := self define: (self freshName: 'LayoutPlain') instVars: #(#alpha #beta) classVars: #().
	self assert: 'none' equals: (refusal value: class value: #(#alpha #beta #gamma)).
	#(#(#beta #alpha) #(#alpha) #(#gamma #alpha #beta)) do: [ :names |
		self assert: ((refusal value: class value: names) includesSubstring: 'only added behind all others') ].
	#(#(#alpha #beta #self) #(#alpha #beta #'two words') #(#alpha #beta #'')) do: [ :names |
		self assert: ((refusal value: class value: names) includesSubstring: 'is no name of an instance variable') ].
	self assert: ((refusal value: class class value: #(#gamma)) includesSubstring: 'names no class').
	self assert: ((refusal value: RemoteStandInFixture value: #(#gamma)) includesSubstring: 'remote objects').
	self assert: ((refusal value: Interval value: #(#gamma)) includesSubstring: 'value class').
	self assert: ((refusal value: BlockClosure value: #(#gamma)) includesSubstring: 'the runtime protects').
	self assert: ((refusal value: OrderedCollection value: #(#gamma)) includesSubstring: 'kernel package').
	self assert: ((refusal value: MessageNotUnderstood value: #(#gamma)) includesSubstring: 'kernel package').
	below := Behavior primDefine: { #name -> (self freshName: 'LayoutBelow'). #superclass -> class. #instVars -> #(#own) }.
	self assert: ((refusal value: class value: #(#alpha #beta #gamma)) includesSubstring: 'no class below has variables of its own').
	self assert: 'none' equals: (refusal value: below value: #(#own #gamma)).
	self assert: ((refusal value: below value: #(#own #alpha)) includesSubstring: 'would have two variables alpha')
]
