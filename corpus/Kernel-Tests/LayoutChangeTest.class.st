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

{ #category : #support }
LayoutChangeTest >> install: aSource in: aClass [
	| method |
	method := MethodCompiler compile: aSource in: aClass.
	aClass addSelector: method selector withMethod: method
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
	"Classes that refuse every change, and names that no variable can have, each with a text that says why."
	| class below refusal |
	refusal := [ :each :names |
		[ Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { each. names } }. #check -> true }. 'none' ]
			on: InvalidDeclaration
			do: [ :e | e return: e messageText ] ].
	class := self define: (self freshName: 'LayoutPlain') instVars: #(#alpha #beta) classVars: #().
	self assert: 'none' equals: (refusal value: class value: #(#alpha #beta #gamma)).
	#(#(#beta #alpha) #(#alpha) #(#gamma #alpha #beta) #()) do: [ :names |
		self assert: 'none' equals: (refusal value: class value: names) ].
	#(#(#alpha #beta #self) #(#alpha #beta #'two words') #(#alpha #beta #'')) do: [ :names |
		self assert: ((refusal value: class value: names) includesSubstring: 'is no name of an instance variable') ].
	self assert: ((refusal value: class class value: #(#gamma)) includesSubstring: 'names no class').
	self assert: ((refusal value: RemoteStandInFixture value: #(#gamma)) includesSubstring: 'remote objects').
	self assert: ((refusal value: Interval value: #(#gamma)) includesSubstring: 'value class').
	self assert: ((refusal value: BlockClosure value: #(#gamma)) includesSubstring: 'the runtime protects').
	self assert: ((refusal value: OrderedCollection value: #(#gamma)) includesSubstring: 'kernel package').
	self assert: ((refusal value: MessageNotUnderstood value: #(#gamma)) includesSubstring: 'kernel package').
	below := Behavior primDefine: { #name -> (self freshName: 'LayoutBelow'). #superclass -> class. #instVars -> #(#own) }.
	self assert: 'none' equals: (refusal value: class value: #(#alpha #beta #gamma)).
	self assert: 'none' equals: (refusal value: below value: #(#own #gamma)).
	self assert: ((refusal value: below value: #(#own #alpha)) includesSubstring: 'would have two variables alpha')
]

{ #category : #tests }
LayoutChangeTest >> testEveryVariableKeepsItsContentsWhereverItGoes [
	"One variable goes, one comes first, the others change their places, one of them under another name,
	and the class below with variables of its own follows with its methods and indexed slots: each
	object has under each name what it had."
	| class below above instance counts |
	class := self define: (self freshName: 'LayoutMoved') instVars: #(#alpha #beta #gamma) classVars: #().
	below := Behavior primDefine: { #name -> (self freshName: 'LayoutMovedBelow'). #superclass -> class. #type -> #variable. #instVars -> #(#own #other) }.
	self install: 'both ^ { alpha. gamma }' in: class.
	self install: 'all ^ { alpha. gamma. own. other. [ own ] value }' in: below.
	above := class new.
	#(#alpha #beta #gamma) doWithIndex: [ :each :index | above instVarNamed: each put: index ].
	instance := below basicNew: 2.
	#(#alpha #beta #gamma #own #other) doWithIndex: [ :each :index | instance instVarNamed: each put: index * 10 ].
	instance basicAt: 1 put: #first; basicAt: 2 put: #second.
	counts := Behavior primReshape: {
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#classes -> { { class. #(#new #third #alpha) }. { below. #(#other #own) } }.
		#renamed -> { { class. #gamma. #third } } }.
	self assert: 2 equals: counts size.
	"One instance and one method of each."
	self assert: #(#(1 1) #(1 1)) asArray printString equals: (counts collect: [ :each | { each at: 2. each at: 3 } ]) asArray printString.
	self assert: #(1 3) asArray equals: (above perform: #both).
	self assert: #(10 30 40 50 40) asArray equals: (instance perform: #all).
	self assert: #(nil 3 1) asArray equals: ((1 to: 3) collect: [ :index | above instVarAt: index ]) asArray.
	self assert: #(nil 30 10 50 40) asArray equals: ((1 to: 5) collect: [ :index | instance instVarAt: index ]) asArray.
	self assert: #(#first #second) asArray equals: { instance basicAt: 1. instance basicAt: 2 }.
	self assert: 2 equals: instance basicSize
]

{ #category : #tests }
LayoutChangeTest >> testAVariableMovesToTheClassAboveAndBack [
	"Both headers in one change: the contents go along where the object's class still has the variable. In
	two changes the first one is refused, for an object would have two variables of one name."
	| class below var above var instance var move |
	class := self define: (self freshName: 'LayoutUpper') instVars: #(#alpha) classVars: #().
	class privateSealDefined.
	class primBind.
	below := Behavior primDefine: { #name -> (self freshName: 'LayoutLower'). #superclass -> class. #instVars -> #(#beta #gamma) }.
	below privateSealDefined.
	below primBind.
	[ self install: 'sum ^ alpha + beta + gamma' in: below.
	above := class new instVarNamed: #alpha put: 1; yourself.
	instance := below new instVarNamed: #alpha put: 1; instVarNamed: #beta put: 20; instVarNamed: #gamma put: 300; yourself.
	move := [ :upper :lower |
		Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { class. upper }. { below. lower } } } ].
	self should: [ Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { class. #(#alpha #beta) } } } ] raise: InvalidDeclaration.
	move value: #(#beta #alpha) value: #(#gamma).
	self assert: 321 equals: (instance perform: #sum).
	self assert: nil equals: (above instVarNamed: #beta).
	above instVarNamed: #beta put: #ofItsOwn.
	move value: #(#alpha) value: #(#gamma #beta).
	self assert: 321 equals: (instance perform: #sum).
	self assert: 1 equals: class instSize.
	self assert: 1 equals: (above instVarAt: 1) ]
		ensure: [ Smalltalk removeKey: below name. Smalltalk removeKey: class name ]
]

{ #category : #tests }
LayoutChangeTest >> testWhatTheChangeHasToSay [
	"D274: a variable that goes while another one comes may be the same under another name, so the change
	says whether it is. And a method that uses what is removed comes along, or refuses the change; what a
	block holds refuses nothing, and signals."
	| class var instance var block var change var texts |
	class := self define: (self freshName: 'LayoutSays') instVars: #(#amount #other) classVars: #().
	class privateSealDefined.
	class primBind.
	[ self install: 'amount ^ amount' in: class.
	self install: 'block ^ [ amount := amount + 1. amount ]' in: class.
	instance := class new instVarNamed: #amount put: 7; yourself.
	block := instance perform: #block.
	change := [ :extra |
		[ Behavior primReshape: {
			#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
			#classes -> { { class. #(#balance #other) } } } , extra. 'done' ]
			on: InvalidDeclaration, CompilationError do: [ :e | e return: e class name , ' ' , e messageText ] ].
	texts := { change value: #(). change value: { #renamed -> #() } }.
	self assert: ((texts at: 1) includesSubstring: 'InvalidDeclaration').
	self assert: ((texts at: 1) includesSubstring: 'loses the variable amount and gets balance').
	self assert: ((texts at: 2) includesSubstring: 'CompilationError').
	self assert: ((texts at: 2) includesSubstring: '>>amount uses amount').
	self assert: ((texts at: 2) includesSubstring: '>>block uses amount').
	self assert: 7 equals: (instance instVarNamed: #amount).
	self assert: 'done' equals: (change value: { #renamed -> { { class. #amount. #balance } } }).
	self assert: 7 equals: (instance instVarNamed: #balance).
	self assert: 8 equals: block value.
	self assert: 8 equals: (instance perform: #amount).
	Behavior primReshape: {
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#classes -> { { class. #(#other) } }.
		#methods -> (#('amount ^ 0' 'block ^ nil') collect: [ :each | self method: each for: class compiledIn: class ]) asArray }.
	self should: [ block value ] raise: FieldRemoved.
	self assert: 0 equals: (instance perform: #amount) ]
		ensure: [ Smalltalk removeKey: class name ]
]

{ #category : #tests }
LayoutChangeTest >> testAFootprintFollowsItsVariable [
	"§4.23.4: a temporary footprint over a named variable, lent or not, is one over the variable. A change
	gives it the number that the variable has then; over a removed one it is no valid footprint. The
	child that borrows alpha makes the change itself."
	| class region seen |
	class := self define: (self freshName: 'LayoutLent') instVars: #(#alpha #beta #gamma) classVars: #().
	region := OwnedRegion create.
	seen := TaskScope run: [ :scope |
		(scope
			fork: [ :authority | LayoutChangeTest seenBesideAChangeOf: class under: (authority allocationNamed: #growth) ]
			under: (AllocationRequest into: region named: #growth)) value ].
	self
		assert: '#(#stored #refused 1 #stored #refused #refused true false true 3 2 2 #child 3 5 #InvalidFootprint)'
		equals: seen
]

{ #category : #support }
LayoutChangeTest class >> try: aBlock [
	"What aBlock answers, or what refused it."
	^ [ aBlock value ] on: Error do: [ :e | e return: ((e isKindOf: OwnershipError) ifTrue: [ #refused ] ifFalse: [ e class name asSymbol ]) ]
]

{ #category : #support }
LayoutChangeTest class >> seenBesideAChangeOf: aClass under: aLease [
	"testAFootprintFollowsItsVariable's builder: what its child finds before and after the change, then
	the footprints, the variables, and what comes of lending gamma's and beta's old descriptors."
	| object slots log |
	object := aLease allocateDuring: [ aClass new instVarNamed: #alpha put: 1; instVarNamed: #gamma put: 3; yourself ].
	slots := aLease temporarySlotsOf: object indices: #(1 2 3).
	log := OrderedCollection new.
	TaskScope run: [ :scope |
		log addAll: (scope
			fork: [ :inner |
				{ LayoutChangeTest try: [ object instVarNamed: #alpha put: #child. #stored ].
				LayoutChangeTest try: [ object instVarNamed: #gamma put: #child. #stored ].
				(Behavior primReshape: {
					#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
					#classes -> { { aClass. #(#delta #gamma #alpha) } }.
					#renamed -> #() }) size.
				LayoutChangeTest try: [ object instVarNamed: #alpha put: #child. #stored ].
				LayoutChangeTest try: [ object instVarNamed: #gamma put: #child. #stored ].
				LayoutChangeTest try: [ object instVarNamed: #delta put: #child. #stored ] } ]
			under: (BorrowRequest exclusive: (slots at: 1)) asCapturePlan) value ].
	log
		addAll: (slots collect: [ :each | each isValid ]);
		addAll: (slots collect: [ :each | each first ]);
		add: (object instVarNamed: #alpha);
		add: (object instVarNamed: #gamma).
	TaskScope run: [ :scope |
		(scope fork: [ :inner | object instVarNamed: #gamma put: 5 ] under: (BorrowRequest exclusive: (slots at: 3)) asCapturePlan) value ].
	log add: (object instVarNamed: #gamma).
	log add: (TaskScope run: [ :scope |
		self try: [ (scope fork: [ :inner | #ran ] under: (BorrowRequest exclusive: (slots at: 2)) asCapturePlan) value ] ]).
	^ log asArray printString
]

{ #category : #support }
LayoutChangeTest >> ephemeronOn: anInteger of: anObject [
	"Made here, so that no variable of a test holds the key."
	^ Ephemeron key: (anObject instVarAt: anInteger) value: 'payload'
]

{ #category : #support }
LayoutChangeTest >> forget: aClass in: aDictionary [
	"A key that nothing else holds."
	aDictionary at: aClass new put: #forgotten
]

{ #category : #tests }
LayoutChangeTest >> testWhatIsHeldWeakly [
	"The event is a collection with other shapes. An entry under an instance is found again, its
	identity hash being what it was; an ephemeron is cleared whose key the removed variable alone
	held, and one whose key another variable holds is not. Ephemerons of a class of the image's own
	change like other objects: the key stays the first variable, and another one in its place is
	refused."
	| class instance dictionary var lost kept hash own key entry change |
	class := self define: (self freshName: 'LayoutWeak') instVars: #(#alpha #beta) classVars: #().
	instance := class new instVarAt: 1 put: OrderedCollection new; instVarAt: 2 put: OrderedCollection new; yourself.
	dictionary := WeakIdentityKeyDictionary new.
	dictionary at: instance put: #entry.
	self forget: class in: dictionary.
	kept := self ephemeronOn: 1 of: instance.
	lost := self ephemeronOn: 2 of: instance.
	hash := instance identityHash.
	RuntimeDiagnostics collectGarbage.
	self deny: lost isCleared.
	Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { class. #(#gamma #alpha) } }. #renamed -> #() }.
	RuntimeDiagnostics collectGarbage.
	self assert: lost isCleared.
	self deny: kept isCleared.
	self assert: kept key == (instance instVarAt: 2).
	self assert: hash equals: instance identityHash.
	self assert: #entry equals: (dictionary at: instance).
	self assert: 1 equals: (dictionary keys count: [ :each | each notNil ]).
	own := Behavior primDefine: {
		#name -> (self freshName: 'LayoutEphemeron').
		#superclass -> #IdentityObject.
		#type -> #ephemeron.
		#instVars -> #(#key #value #note).
		#category -> #'Layout-Changes'.
		#package -> #'Layout-Changes' }.
	key := class new.
	entry := own basicNew instVarAt: 1 put: key; instVarAt: 2 put: #value; instVarAt: 3 put: #note; yourself.
	lost := own basicNew instVarAt: 1 put: class new; instVarAt: 2 put: #value; instVarAt: 3 put: #note; yourself.
	change := [ :names | Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { own. names } } } ].
	self should: [ change value: #(#value #key #note) ] raise: InvalidDeclaration.
	change value: #(#key #more #note #value).
	RuntimeDiagnostics collectGarbage.
	self assert: { key. nil. #note. #value } equals: ((1 to: 4) collect: [ :index | entry instVarAt: index ]) asArray.
	self assert: nil equals: (lost instVarAt: 1)
]
