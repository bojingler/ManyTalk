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
LayoutChangeTest >> testTheSourcePositionAfterAChange [
	"A variable before another one changes the numbers in the code, and the source is the code's still (§28.1)."
	| class instance |
	class := self define: (self freshName: 'LayoutPosition') instVars: #(#alpha) classVars: #().
	self install: 'place ^ { alpha. thisContext sourceText. [ alpha printString -> thisContext sourceText ] value }' in: class.
	instance := class new instVarNamed: #alpha put: 7; yourself.
	Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { class. #(#beta #alpha) } }. #update -> #(). #methods -> #() }.
	self assert: #(#beta #alpha) asArray equals: class instVarNames asArray.
	self assert: { 7. 'thisContext sourceText'. '7' -> 'thisContext sourceText' } equals: (instance perform: #place)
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

{ #category : #support }
LayoutChangeTest class >> try: names of: aClass methods: sources in: aTwin and: pairs [
	"primReshape: with the methods of sources, compiled in aTwin. How many code objects of aClass got other
	numbers, or the class of what refused it."
	^ [ | answer |
		answer := Behavior primReshape: {
			#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
			#renamed -> #().
			#classes -> { { aClass. names } }.
			#methods -> (sources collect: [ :each | { aClass. (MethodCompiler modelFor: each in: aTwin). each. #accessing } ]) asArray } , pairs.
		(answer first) at: 3 ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #tests }
LayoutChangeTest >> testCodeThatNoChangeInstalledIsNobodys [
	"What a check brought, and what a refused change brought, was compiled for a layout that never came: its
	numbers are of no variable of the class, or of another one. The next changes don't see it. One that took it for
	code of the class ended the program."
	| name class twin instance |
	name := self freshName: 'LayoutLeft'.
	class := self define: name instVars: #(#alpha) classVars: #().
	twin := self define: name instVars: #(#alpha #beta #gamma) classVars: #().
	self install: 'alpha ^ [ alpha ] value' in: class.
	instance := class new instVarNamed: #alpha put: 7; yourself.
	self assert: 0 equals: (self class try: #(#alpha #beta #gamma) of: class methods: #('beta ^ [ beta ] value' 'gamma: x gamma := x') in: twin and: { #check -> true }).
	self assert: 1 equals: (self class try: #(#zero #alpha) of: class methods: #() in: twin and: #()).
	self assert: 7 equals: instance alpha.
	"A second method that doesn't fit the change, and a selector that no class may define: the first is made by then."
	self assert: #CompilationError equals: (self class try: #(#alpha #beta) of: class methods: #('beta ^ beta' 'gamma ^ gamma') in: twin and: #()).
	self assert: 1 equals: (self class try: #(#alpha) of: class methods: #() in: twin and: #()).
	self assert: #InvalidDeclaration equals: (self class try: #(#alpha #beta #gamma) of: class methods: #('gamma ^ [ gamma ]' '= other ^ self identityHash') in: twin and: { #update -> { { class. { #name -> #Other } } } }).
	self assert: 1 equals: (self class try: #(#zero #alpha) of: class methods: #() in: twin and: #()).
	self assert: { 7. nil. 2 } equals: { instance alpha. instance instVarNamed: #zero. class instSize }
]

{ #category : #tests }
LayoutChangeTest >> testCodeThatNoChangeInstalledTakesNoEntry [
	"Its numbers exist, and mean other variables: a variable that goes would be looked for by name on its account,
	and a class has room for 256 of these. Only the code that the class has is counted."
	| name class twin |
	name := self freshName: 'LayoutEntries'.
	class := self define: name instVars: #(#alpha #omega) classVars: #().
	twin := self define: name instVars: #(#omega #alpha) classVars: #().
	self install: 'omega ^ omega' in: class.
	self assert: 1 equals: (self class try: #(#omega #alpha) of: class methods: #('alpha ^ alpha' 'both ^ [ omega -> alpha ]') in: twin and: { #check -> true }).
	self assert: 1 equals: (self class try: #(#omega) of: class methods: #() in: twin and: #()).
	self assert: nil equals: class new omega
]

{ #category : #tests }
LayoutChangeTest >> testCodeThatAProgramKeepsFollowsItsClass [
	"A method that was compiled and never installed is code of its class as it was then. Whoever keeps it may
	install it after any changes: it means the variables that it meant, and a block that it made too. Where its
	variable has gone it signals."
	| name class twin kept instance block |
	name := self freshName: 'LayoutKept'.
	class := self define: name instVars: #(#alpha #omega) classVars: #().
	twin := self define: name instVars: #(#alpha #omega) classVars: #().
	kept := #('omega ^ omega' 'block ^ [ omega ]' 'alpha ^ alpha') collect: [ :each | MethodCompiler compile: each in: class ].
	instance := class new instVarNamed: #alpha put: 1; instVarNamed: #omega put: 2; yourself.
	self assert: 3 equals: (self class try: #(#zero #alpha #omega) of: class methods: #() in: twin and: #()).
	kept do: [ :each | class addSelector: each selector withMethod: each ].
	block := instance block.
	self assert: { 1. 2. 2 } equals: { instance alpha. instance omega. block value }.
	self assert: 3 equals: (self class try: #(#omega) of: class methods: #() in: twin and: #()).
	self assert: { 2. 2 } equals: { instance omega. block value }.
	self should: [ instance alpha ] raise: FieldRemoved
]

{ #category : #tests }
LayoutChangeTest >> testChecksAndRefusalsBesideChanges [
	"Several processes at once: two that only check, and two whose change is refused, each with methods for its own idea of the
	class, beside one that moves the variables again and again and one that saves methods. What one of them has prepared is
	nobody's code while the event of another comes."
	| name class first second instance stop rounds answers others |
	name := self freshName: 'LayoutBeside'.
	class := self define: name instVars: #(#alpha) classVars: #().
	first := self define: name instVars: #(#alpha #beta #gamma) classVars: #().
	second := self define: name instVars: #(#beta #gamma #alpha) classVars: #().
	self install: 'alpha ^ [ alpha ] value' in: class.
	instance := SharedRegion create allocateDuring: [ class new instVarNamed: #alpha put: 7; yourself ].
	stop := SharedStorage size: 1 initial: false.
	rounds := SharedStorage size: 5 initial: 0.
	others := (1 to: 5) collect: [ :index |
		Task execute: [
			| seen twin names |
			twin := index odd ifTrue: [ first ] ifFalse: [ second ].
			names := twin instanceVariableNames.
			seen := Set new.
			[ stop at: 1 ] whileFalse: [
				| answer |
				answer := index = 5
					ifTrue: [ class addSelector: #again withMethod: (MethodCompiler compile: 'again ^ [ alpha ]' in: class). 0 ]
					ifFalse: [
						LayoutChangeTest
							try: names
							of: class
							methods: (index <= 2 ifTrue: [ #('gamma ^ [ gamma ]' 'beta: x beta := x') ] ifFalse: [ #('gamma ^ [ gamma ]' 'delta ^ self') ])
							in: twin
							and: (index <= 2 ifTrue: [ { #check -> true } ] ifFalse: [ { #update -> { { class. { #name -> #Other } } } } ]) ].
				seen add: (answer isSymbol ifTrue: [ answer ] ifFalse: [ #checked ]).
				rounds at: index put: (rounds at: index) + 1.
				Processor yield ].
			seen asArray asReadOnlyCopy ] ].
	answers := (1 to: 12) collect: [ :index |
		| var done |
		"Each of the others has been round once more."
		[ (1 to: 5) allSatisfy: [ :each | (rounds at: each) >= index ] ] whileFalse: [ Processor yield ].
		[ done := self class try: (index odd ifTrue: [ #(#zero #alpha) ] ifFalse: [ #(#alpha) ]) of: class methods: #() in: first and: #().
		done == #CodeChangeConflict ] whileTrue.
		self assert: 7 equals: instance alpha.
		done isInteger ].
	stop at: 1 put: true.
	others do: [ :each |
		each observation value do: [ :seen |
			self assert: (#(#checked #CodeChangeConflict #InvalidDeclaration) includes: seen) description: seen ] ].
	self assert: (answers allSatisfy: [ :each | each ]).
	self assert: { 1. 7 } equals: { class instSize. instance alpha }
]

{ #category : #tests }
LayoutChangeTest >> testMethodsSavedBesideChanges [
	"Two processes save a method of the class all the time, while another one moves its variable. The code that is replaced
	lies about until the next collection, and every event finds some that it hadn't seen: it comes to an end all the same.
	It went round for ever, and every other process waited for it."
	| name class instance stop rounds savers |
	name := self freshName: 'LayoutSaved'.
	class := self define: name instVars: #(#alpha) classVars: #().
	instance := class new instVarNamed: #alpha put: 7; yourself.
	stop := SharedStorage size: 1 initial: false.
	rounds := SharedStorage size: 2 initial: 0.
	savers := (1 to: 2) collect: [ :index |
		Task execute: [
			[ stop at: 1 ] whileFalse: [
				class addSelector: #again withMethod: (MethodCompiler compile: 'again ^ [ alpha ] value' in: class).
				rounds at: index put: (rounds at: index) + 1 ].
			true ] ].
	1 to: 30 do: [ :index |
		| before |
		before := rounds at: index \\ 2 + 1.
		[ (rounds at: index \\ 2 + 1) > before ] whileFalse: [ Processor yield ].
		[ (self class try: (index odd ifTrue: [ #(#zero #alpha) ] ifFalse: [ #(#alpha) ]) of: class methods: #() in: class and: #()) isInteger ] whileFalse.
		self assert: 7 equals: instance again ].
	stop at: 1 put: true.
	savers do: [ :each | self assert: each observation value ].
	self assert: 1 equals: class instSize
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
LayoutChangeTest >> testACheckCountsWhatWouldBeLost [
	"For each variable that goes, in the variables' order, the instances with something other than nil in it:
	of the class and of the one below, whose own variables stay; garbage is none of them. A renamed
	variable loses nothing, and neither the event itself nor a check without a removal counts."
	| name class below kept check lost |
	name := self freshName: 'LayoutLost'.
	class := self define: name instVars: #(#alpha #beta #gamma) classVars: #().
	below := Behavior primDefine: {
		#name -> (name , 'Below') asSymbol.
		#superclass -> class.
		#instVars -> #(#delta).
		#package -> #'Layout-Changes' }.
	kept := { class new. class new. below new. below new. below new }.
	kept do: [ :each | each instVarNamed: #gamma put: 1 ].
	(kept at: 1) instVarNamed: #alpha put: false.
	(kept at: 3) instVarNamed: #alpha put: kept.
	(kept at: 4) instVarNamed: #delta put: 1.
	100 timesRepeat: [ class new instVarNamed: #alpha put: 1; instVarNamed: #beta put: 1 ].
	check := [ :names :renamed |
		Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { class. names } }. #renamed -> renamed. #check -> true } ].
	lost := [ :answer | { class. below } collect: [ :each | ((answer detect: [ :entry | (entry at: 1) == each ]) at: 4) asArray ] ].
	self assert: { #(1 0 2) asArray. #(1 0 3) asArray } equals: (lost value: (check value: #() value: #())).
	self assert: { #(2) asArray. #(3) asArray } equals: (lost value: (check value: #(#beta #alpha) value: #())).
	self assert: { #(0 2) asArray. #(0 3) asArray } equals: (lost value: (check value: #(#first) value: { { class. #alpha. #first } })).
	self assert: { #() asArray. #() asArray } equals: (lost value: (check value: #(#gamma #beta #alpha #delta1) value: #())).
	self assert: 3 equals: class instSize.
	self assert: #(3 3) asArray equals: ((Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { class. #(#alpha #beta) } } }) collect: [ :each | each size ]) asArray
]

{ #category : #tests }
LayoutChangeTest >> testMoreValuesThanAgreedRefuseTheChange [
	"The event compares by itself, for somebody was asked before and the objects went on: with #agreed, more
	instances than that with something in a variable that goes refuse it, those of the class below counted
	with them and garbage not, before anything changes. As many or fewer are taken, and a check compares
	nothing. It goes for one changed class."
	| name class below kept change |
	name := self freshName: 'LayoutAgreed'.
	class := self define: name instVars: #(#alpha #beta #gamma) classVars: #().
	below := Behavior primDefine: { #name -> (name , 'Below') asSymbol. #superclass -> class. #instVars -> #(#delta). #package -> #'Layout-Changes' }.
	kept := { class new. class new. below new }.
	kept do: [ :each | each instVarNamed: #gamma put: 1; instVarNamed: #beta put: 2 ].
	(kept at: 1) instVarNamed: #alpha put: false.
	100 timesRepeat: [ class new instVarNamed: #alpha put: 1; instVarNamed: #gamma put: 1 ].
	change := [ :agreed :check | Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { class. #(#beta) } }. #agreed -> agreed. #check -> check } ].
	#( #() #(1) #(1 2) #(0 3) ) do: [ :agreed |
		| text |
		text := [ change value: agreed value: false. 'made' ] on: InvalidDeclaration do: [ :error | error return: error messageText ].
		self assert: (text includesSubstring: 'more objects have a value in a variable that goes than the change says') description: text ].
	self should: [ change value: #(#many) value: false ] raise: InvalidDeclaration.
	self should: [ Behavior primReshape: { #layoutEpoch -> RuntimeDiagnostics layoutEpoch. #classes -> { { class. #(#beta) }. { below. #() } }. #agreed -> #(1 3) } ] raise: InvalidDeclaration.
	self assert: 3 equals: class instSize.
	self assert: { #(1 2) asArray. #(0 1) asArray } equals: ((change value: #() value: true) collect: [ :each | (each at: 4) asArray ]) asArray.
	change value: #(1 3) value: false.
	self assert: #(1 2) asArray equals: { class instSize. below instSize }.
	self assert: #(2 2 2) asArray equals: (kept collect: [ :each | each instVarNamed: #beta ])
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
	"One instance and one method of each, the second one's with a block."
	self assert: #(#(1 1) #(1 2)) asArray printString equals: (counts collect: [ :each | { each at: 2. each at: 3 } ]) asArray printString.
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

{ #category : #'tests - deep copies' }
LayoutChangeTest >> testADeepCopyUnderWayFindsEachVariableAgain [
	"§28.3, D180: the class changes while a deep copy makes the copy of the first part: another order,
	another name for a variable that is still to come and for the one under way, names exchanged, a
	variable more in front, one less. Afterwards each variable of the copy holds a copy of its own of what
	the original has in the same variable now, and a store into the copy reaches nothing of the original."
	| names |
	names := #(#first #second #third).
	self
		copyWhile: #(#first #second #third) and: #() expecting: names;
		copyWhile: #(#third #second #first) and: #() expecting: #(#third #second #first);
		copyWhile: #(#first #other #third) and: #(#(#second #other)) expecting: names;
		copyWhile: #(#other #second #third) and: #(#(#first #other)) expecting: names;
		copyWhile: #(#first #third #second) and: #(#(#second #third) #(#third #second)) expecting: names;
		copyWhile: #(#second #first #third) and: #(#(#first #second) #(#second #first)) expecting: names;
		copyWhile: #(#new #first #second #third) and: #() expecting: #(nil #first #second #third);
		copyWhile: #(#first #third) and: #() expecting: #(#first #third);
		copyWhile: #(#third) and: #() expecting: #(#third)
]

{ #category : #'tests - deep copies' }
LayoutChangeTest >> copyWhile: newNames and: pairs expecting: contents [
	"Copy an object whose variables first, second and third hold parts of these names, and give the
	class newNames while the first part is copied, with the pairs renamed. The copy then holds copies
	of the parts that contents names, in the order of newNames."
	| class original copy |
	class := self define: (self freshName: 'LayoutCopied') instVars: #(#first #second #third) classVars: #().
	original := class new.
	#(#first #second #third) do: [ :each | original instVarNamed: each put: (LayoutChangePart named: each) ].
	(original instVarNamed: #first) whenCopied: [ self reshape: class to: newNames and: pairs ].
	copy := original deepCopy.
	self assert: newNames asArray equals: (class instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
	1 to: contents size do: [ :index |
		| part its |
		part := original instVarAt: index.
		its := copy instVarAt: index.
		self assert: (contents at: index) equals: (part isNil ifTrue: [ nil ] ifFalse: [ part name ]).
		self assert: (contents at: index) equals: (its isNil ifTrue: [ nil ] ifFalse: [ its name ]).
		self assert: (part isNil or: [ (part == its) not ]) description: newNames printString , ': ' , (contents at: index) printString , ' is the original''s' ]
]

{ #category : #'tests - deep copies' }
LayoutChangeTest >> testAPartThatHasAnotherPartAsItsCopyIsStoredOnce [
	"One part answers the next one as its copy, this one the third, and that one is copied: each variable
	gets what its own part answers, and what is stored in one is not taken for the original of another. So it is
	with the variables as they are, and where they change their places and names while the second is asked."
	| names |
	names := #(#first #second #third).
	{ [ :class | nil ].
		[ :class | self reshape: class to: #(#third #first #second) and: #() ].
		[ :class | self reshape: class to: #(#first #third #second) and: #(#(#second #third) #(#third #second)) ].
		[ :class | self reshape: class to: #(#other #second #third) and: #(#(#first #other)) ] } do: [ :change |
		| class original parts copy |
		class := self define: (self freshName: 'LayoutPassed') instVars: names classVars: #().
		original := class new.
		parts := (names collect: [ :each | LayoutChangePart named: each ]) asArray.
		names with: parts do: [ :name :part | original instVarNamed: name put: part ].
		(parts at: 1) copiedAs: (parts at: 2).
		(parts at: 2) copiedAs: (parts at: 3); whenCopied: [ change value: class ].
		copy := original deepCopy.
		1 to: 3 do: [ :index |
			| part its |
			part := original instVarAt: index.
			its := copy instVarAt: index.
			part == (parts at: 1) ifTrue: [ self assert: its == (parts at: 2) ].
			part == (parts at: 2) ifTrue: [ self assert: its == (parts at: 3) ].
			part == (parts at: 3) ifTrue: [
				self deny: its == part.
				self assert: #third equals: its name ] ] ]
]

{ #category : #support }
LayoutChangeTest >> reshape: aClass to: names and: pairs [
	"Give aClass the variables names, with the pairs { old. new } renamed."
	Behavior primReshape: {
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#classes -> { { aClass. names } }.
		#renamed -> (pairs collect: [ :pair | { aClass. pair at: 1. pair at: 2 } ]) asArray }
]

{ #category : #'tests - deep copies' }
LayoutChangeTest >> testAVariableMovesUpWhileItsClassIsCopied [
	"A class that copies its own state and leaves the variables of the classes below it to
	deepCopyNamedSlotsAfter:in: gets one of these while that is under way. The variable holds a copy all the same."
	| above below original copy copies |
	above := self define: (self freshName: 'LayoutAbove') instVars: #(#one) classVars: #().
	below := Behavior primDefine: {
		#name -> (self freshName: 'LayoutBelow').
		#superclass -> above.
		#instVars -> #(#first #second #third).
		#category -> #'Layout-Changes'.
		#package -> #'Layout-Changes' }.
	original := below new.
	#(#first #second #third) do: [ :each | original instVarNamed: each put: (LayoutChangePart named: each) ].
	(original instVarNamed: #first) whenCopied: [
		Behavior primReshape: {
			#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
			#classes -> { { above. #(#one #third) }. { below. #(#second #first) } } } ].
	copy := original shallowCopy.
	copies := DeepCopies new.
	copies at: original put: copy.
	copy deepCopyNamedSlotsAfter: above in: copies.
	#(#first #second #third) do: [ :each |
		self assert: each equals: (copy instVarNamed: each) name.
		self deny: (copy instVarNamed: each) == (original instVarNamed: each) ]
]

{ #category : #'tests - deep copies' }
LayoutChangeTest >> testADeferredPartFindsItsVariableAgain [
	"DeepCopies' hook for an extension: what the walk kept as itself is replaced where it lies, though
	the variable has another name and another place by then, and one that is gone is passed over."
	| class original walk copy |
	class := self define: (self freshName: 'LayoutDeferred') instVars: #(#first #second #third) classVars: #().
	original := class new.
	original
		instVarNamed: #first put: (WeakElementFixture number: 1);
		instVarNamed: #second put: (WeakElementFixture number: 2);
		instVarNamed: #third put: (WeakElementFixture number: 3).
	walk := DeepCopyDeferringFixture new.
	walk walk: original.
	self assert: 3 equals: walk deferred size.
	Behavior primReshape: {
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#classes -> { { class. #(#more #third #other) } }.
		#renamed -> { { class. #first. #other } } }.
	walk afterWalk.
	copy := walk result.
	self assert: #(nil 3 1) asArray equals: ((1 to: 3) collect: [ :index | (copy instVarAt: index) ifNotNil: [ :each | each number ] ]) asArray.
	2 to: 3 do: [ :index | self deny: (copy instVarAt: index) == (original instVarAt: index) ]
]

{ #category : #'tests - deep copies' }
LayoutChangeTest >> testASubclassAddsItsVariablesToARebuiltCollection [
	"A Set of its own class: Set rebuilds its members, and the variables behind its own are copied as
	in any other object, in whatever order they stand by then."
	| class original copy |
	class := Behavior primDefine: {
		#name -> (self freshName: 'LayoutSet').
		#superclass -> #Set.
		#instVars -> #(#first #second).
		#category -> #'Layout-Changes'.
		#package -> #'Layout-Changes' }.
	original := class new.
	original add: #member.
	original instVarNamed: #first put: (LayoutChangePart named: #first).
	original instVarNamed: #second put: (LayoutChangePart named: #second).
	(original instVarNamed: #first) whenCopied: [
		Behavior primReshape: {
			#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
			#classes -> { { class. #(#second #other) } }.
			#renamed -> { { class. #first. #other } } } ].
	copy := original deepCopy.
	self assert: (copy includes: #member).
	self assert: #(#second #first) asArray equals: { (copy instVarNamed: #second) name. (copy instVarNamed: #other) name }.
	self deny: (copy instVarNamed: #second) == (original instVarNamed: #second).
	self deny: (copy instVarNamed: #other) == (original instVarNamed: #other)
]

{ #category : #tests }
LayoutChangeTest >> testAllVariablesInOneStep [
	"basicNamedSlotsAfter:names: and basicReplaceNamedSlots:by:from:to:after:, which a walk over an object's
	variables with sends in between rests on. A name that no variable has is an error, never nothing."
	| above below object |
	above := self define: (self freshName: 'LayoutAbove') instVars: #(#one #two) classVars: #().
	below := Behavior primDefine: {
		#name -> (self freshName: 'LayoutBelow').
		#superclass -> above.
		#instVars -> #(#three #four).
		#category -> #'Layout-Changes'.
		#package -> #'Layout-Changes' }.
	object := below new.
	1 to: 4 do: [ :index | object instVarAt: index put: index * 10 ].
	self assert: #(10 20 30 40) asArray equals: (object basicNamedSlotsAfter: nil names: false).
	self assert: #(30 40) asArray equals: (object basicNamedSlotsAfter: above names: false).
	self assert: #(#three 30 #four 40) asArray equals: ((object basicNamedSlotsAfter: above names: true) collect: [ :each | each isString ifTrue: [ each asSymbol ] ifFalse: [ each ] ]) asArray.
	self assert: 0 equals: (object basicNamedSlotsAfter: below names: true) size.
	self assert: 0 equals: ([ :x | x ] basicNamedSlotsAfter: nil names: true) size.
	self assert: 0 equals: (3 basicNamedSlotsAfter: nil names: false) size.
	"One that is the old of another: all are looked up before the first is stored. And none that isn't there."
	self assert: (object basicReplaceNamedSlots: #(30 40 50) asArray by: #(40 30 1) asArray from: 1 to: 3 after: above).
	self assert: #(10 20 40 30) asArray equals: (object basicNamedSlotsAfter: nil names: false).
	"A new one that is an old one still to come waits for that one's turn."
	self deny: (object basicReplaceNamedSlots: #(40 30) asArray by: #(30 nil) asArray from: 1 to: 1 after: above).
	self assert: #(10 20 40 30) asArray equals: (object basicNamedSlotsAfter: nil names: false).
	self assert: (object basicReplaceNamedSlots: #(40 30) asArray by: #(30 5) asArray from: 1 to: 2 after: above).
	self assert: #(10 20 30 5) asArray equals: (object basicNamedSlotsAfter: nil names: false).
	"What the class above has is stored into where the object is nowhere else."
	object instVarAt: 2 put: 30.
	self assert: (object basicReplaceNamedSlots: #(10 30) asArray by: #(1 2) asArray from: 1 to: 2 after: above).
	self assert: #(1 30 2 5) asArray equals: (object basicNamedSlotsAfter: nil names: false).
	#( (#(1 2) #(1) 1 1) (#(1 2) #(1 2) 0 1) (#(1 2) #(1 2) 2 1) (#(1 2) #(1 2) 1 3) ) do: [ :row |
		self
			should: [ object basicReplaceNamedSlots: (row at: 1) asArray by: (row at: 2) asArray from: (row at: 3) to: (row at: 4) after: nil ]
			raise: InvalidArgument ].
	self should: [ object basicReplaceNamedSlots: nil by: nil from: 1 to: 1 after: nil ] raise: InvalidArgument.
	self should: [ object basicNamedSlotsAfter: 3 names: true ] raise: InvalidArgument.
	self should: [ object instVarNamed: #five ] raise: InvalidArgument.
	self should: [ object instVarNamed: #five put: 1 ] raise: InvalidArgument
]

{ #category : #tests }
LayoutChangeTest >> testAProjectionKeepsItsVariables [
	"An export projection names variables: a change that takes one away or calls it something else is
	refused, for the class itself and for one above it, and another order is not."
	| name class try |
	name := self freshName: 'LayoutProjected'.
	PackageManager apply: (ClassSave
		package: #'Conformance-Schemas'
		definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ''label'', ''rest'' ], #exportProjection : { #fields : { #label : #immutableText } }, #category : ''Conformance-Schemas'' }'
		comment: nil
		newVersion: false
		methods: #()).
	class := Smalltalk at: name.
	try := [ :names :pairs |
		[ Behavior primReshape: {
			#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
			#classes -> { { class. names } }.
			#renamed -> pairs }. #changed ] on: InvalidDeclaration do: [ :e | e return: e messageText ] ].
	[ self assert: ((try value: #(#rest) value: #()) includesSubstring: 'names label').
	self assert: ((try value: #(#rest #title) value: { { class. #label. #title } }) includesSubstring: 'names label').
	self assert: 2 equals: class instSize.
	self assert: #changed equals: (try value: #(#label) value: #()).
	self assert: #changed equals: (try value: #(#more #label) value: #()) ]
		ensure: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | refusal ] ]
]

{ #category : #tests }
LayoutChangeTest >> testARenamingSaysWhatItMeans [
	"Nothing that a change says of a name is passed over, and no variable takes the name of another one,
	whose contents would be lost: in the event as by the tools."
	| name class other try keep update says |
	name := self freshName: 'LayoutRenamed'.
	class := self define: name instVars: #(#owner #limit) classVars: #().
	other := self define: (self freshName: 'LayoutOther') instVars: #(#owner) classVars: #().
	keep := class new instVarNamed: #owner put: 1; instVarNamed: #limit put: 2; yourself.
	try := [ :names :pairs |
		[ Behavior primReshape: {
			#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
			#classes -> { { class. names } }.
			#renamed -> pairs }. #changed ] on: InvalidDeclaration do: [ :e | e return: e messageText ] ].
	says := [ :text :part | self assert: (text includesSubstring: part) description: text ].
	#( (#(#limit) #owner #limit 'already, whose contents would be lost')
	   (#(#owner #limit) #owner #limit 'already, whose contents would be lost')
	   (#(#owner #limit) #owner #owner 'is no other name')
	   (#(#owner #limit) #who #limit 'has no variable who')
	   (#(#owner #limit) #owner #who 'gets no variable who') ) do: [ :row |
		says value: (try value: (row at: 1) value: { { class. row at: 2. row at: 3 } }) value: (row at: 4) ].
	says value: (try value: #(#owner #limit) value: { { other. #owner. #who } }) value: 'doesn''t change'.
	self assert: #(1 2) asArray equals: { keep instVarAt: 1. keep instVarAt: 2 }.
	"The sentences call the class by its name."
	says value: (try value: #(#who #whom) value: { { class. #owner. #who }. { class. #owner. #whom } }) value: 'the change of ' , name asString , ' states owner twice: a variable gets one other name'.
	says value: (try value: #(#who #whom) value: { { class. #owner. #who }. { class. #limit. #who } }) value: ' states who twice'.
	"Two that exchange their names are both spoken of."
	self assert: #changed equals: (try value: #(#limit #owner) value: { { class. #owner. #limit }. { class. #limit. #owner } }).
	self assert: #(1 2) asArray equals: { keep instVarNamed: #limit. keep instVarNamed: #owner }.
	class privateSealDefined.
	class primBind.
	update := [ :variables :pairs |
		PackageManager
			apply: (ClassUpdate
				className: name
				definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ' , variables , ' ], #category : ''Layout-Changes'', #package : #''Layout-Changes'' }'
				comment: nil
				methods: #()
				renamed: pairs)
			ifRefused: [ :refusal | refusal ] ].
	[ says value: (update value: '''owner''' value: { #limit -> #owner }) text value: 'already, whose contents would be lost'.
	says value: (update value: '''limit'', ''owner''' value: { #limit -> #who }) text value: 'write the new name in the place of the old one'.
	self assert: #noChange equals: (update value: '''limit'', ''owner''' value: #()) kind ]
		ensure: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | refusal ] ]
]

{ #category : #tests }
LayoutChangeTest >> testAClassOfTheKernelStaysInItsPackage [
	"What a package of the kernel protects, the layout of its classes for one, would be open to
	any change once a class has left it: no update takes one out, by whatever way."
	| package |
	package := StringBuilder package.
	{
		[ StringBuilder primUpdate: { #package -> #'Layout-Changes' } ].
		[ Behavior primReshape: {
			#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
			#classes -> #().
			#update -> { { StringBuilder. { #package -> #'Layout-Changes' } } } } ]
	} do: [ :each | | text |
		text := [ each value. 'moved' ] on: InvalidDeclaration do: [ :e | e return: e messageText ].
		self assert: (text includesSubstring: 'is the kernel''s and stays there') description: text ].
	self assert: package equals: StringBuilder package
]
