"I warn about a block literal sent to a boundary operation that captures what cannot cross
(ADR-021 B.1; slice A13; §6.8.2–6.8.7), the mirror of mt_compiler::boundaries: the operations the
image declares with <boundaryBlock: position kind: #independent | #structured> (futureUnder:, Task
execute:, parallelCollect: and their kin; position 0 the receiver, n the n-th argument; a brace
array of blocks has each literal block checked; sends are matched by selector, as the receiver's
class is unknown at compile time), a block literal whose compiled manifest holds a var cell no
literal under: plan names (InvalidCapture at run time; a plan that is not a literal Symbol array,
or CapturePlan snapshotting: of one, is not judged), or self — written, or reached through an
instance variable or super — when the method's receiver is an identity object (#owned): always for
an independent operation, for a structured one only without an under: plan, which may lend it. A
method declaring <expectsBoundaryRejection> is not checked; immutable bindings are not judged. The
warnings are BoundaryWarnings with the Rust compiler's texts, the line:column of manytalk build and
lint; compilation never fails for them.

tableFromImage collects the declarations of every method of the image (instance and class side,
a later declaration of a selector replacing an earlier one), as mt_boot::live::boundary_table does
for compilerWarnings; tableFromImageFor: collects them for some selectors only — those a method
sends, selectorsSentIn:, all a method's warnings ask for —, reading only those selectors' methods
(slice WS-K7, the table MethodCompiler warningsFor:in: and the browser's save share);
declare:position:kind:in: builds a table by hand for tests; shareableTable:
turns a table into the read-only form the callbacks of the parallel fixpoint capture (B.5), which
every checking method takes in place of the Dictionary. warningsOf:model:
… takes the parsed method and the MethodModel the CodeGenerator made from it — the manifests are
read from the model's BlockModels by source span, exactly what the runtime resolves. The fixpoint
(B.4) finds none over the corpus, as the build finds none, and BoundaryRulesTest the same warnings
over the lint's fixtures. Pure (ADR-009 P8)."
Class {
	#name : #BoundaryRules,
	#superclass : #IdentityObject,
	#instVars : [ 'table', 'receiverKind', 'className', 'instanceVariables', 'declared', 'blocks', 'warnings' ],
	#category : 'Kernel-Compiler'
}

{ #category : #constants }
BoundaryRules class >> boundaryPragma [
	"The pragma declaring a boundary operation: <boundaryBlock: position kind: #kind>."
	^ #boundaryBlock:kind:
]

{ #category : #constants }
BoundaryRules class >> silencingPragma [
	"The pragma of a method that exercises a rejected capture on purpose."
	^ #expectsBoundaryRejection
]

{ #category : #constants }
BoundaryRules class >> kinds [
	^ #(#independent #structured)
]

{ #category : #tables }
BoundaryRules class >> declare: aSelector position: anInteger kind: aKind in: aDictionary [
	"Declare aSelector in a table (selector -> { position. kind }); a later declaration of the
	same selector replaces the earlier one."
	aDictionary at: aSelector put: (Array with: anInteger with: aKind).
	^ aDictionary
]

{ #category : #tables }
BoundaryRules class >> tableFromPragmas: aCompiledMethod into: aDictionary [
	"Declare the method's selector when its pragmas include a well-formed boundaryBlock:kind:."
	| arguments |
	arguments := aCompiledMethod pragmaAt: self boundaryPragma.
	arguments isNil ifTrue: [ ^ aDictionary ].
	(arguments size = 2 and: [ arguments first isInteger and: [ arguments first >= 0 and: [ self kinds includes: (arguments at: 2) ] ] ])
		ifTrue: [ self declare: aCompiledMethod selector position: arguments first kind: (arguments at: 2) in: aDictionary ].
	^ aDictionary
]

{ #category : #tables }
BoundaryRules class >> tableFromImage [
	"The boundary operations every class and metaclass of the image declares
	(mt_boot::live::boundary_table): each class in Smalltalk allClasses' order, its methods and then
	its metaclass's, a later declaration of a selector replacing an earlier one. Only the classes
	that declare one on either side are visited in that order, which builds the same table: they are
	found in Object withAllSubclasses' order (addClassesOf:declaringTo:) and put in allClasses' order
	by allClasses' own stable sort by name, since allClasses is Object withAllSubclasses sorted by
	name and a stable sort orders a subsequence as it orders the whole (tableFromImageFor:'s argument,
	slice WS-K7). Sorting every class of the image was most of this method's cost; the walk sorts the
	few that declare (slice WS-C9.1, ADR-022's notes of slice C9.1). Under restricted Level 0 the walk
	reads a method dictionary in its first steps, a guard of a speculative attempt (a method
	dictionary is the class's mutable state), so an attempt of this method ends there instead of
	after the whole sort, which the drop threw away and the inline run then did again.
	BoundaryRulesTest compares the table with the walk over every sorted class."
	| table declaring |
	table := Dictionary new.
	declaring := OrderedCollection new.
	self addClassesOf: Object declaringTo: declaring.
	(declaring sorted: [ :a :b | (Behavior nameOf: a) <= (Behavior nameOf: b) ]) do: [ :class |
		(Behavior methodDictionaryOf: class) do: [ :method | self tableFromPragmas: method into: table ].
		(Behavior methodDictionaryOf: (Behavior classOf: class)) do: [ :method | self tableFromPragmas: method into: table ] ].
	^ table
]

{ #category : #tables }
BoundaryRules class >> addClassesOf: aClass declaringTo: aCollection [
	"Add aClass when one of its own methods or of its metaclass's carries the boundary pragma, then,
	depth first, those of its subclasses: Object withAllSubclasses' order, as
	addClassesOf:definingAnyOf:to: walks it (slice WS-C9.1)."
	| subclasses |
	((self declaresIn: aClass) or: [ self declaresIn: (Behavior classOf: aClass) ]) ifTrue: [ aCollection add: aClass ].
	subclasses := Behavior subclassesOf: aClass.
	1 to: subclasses size do: [ :index | self addClassesOf: (subclasses at: index) declaringTo: aCollection ]
]

{ #category : #tables }
BoundaryRules class >> declaresIn: aBehavior [
	"Whether one of aBehavior's own methods carries a boundaryBlock:kind: pragma, well formed or not
	(tableFromPragmas:into: judges it; a class without one declares nothing)."
	^ (Behavior methodDictionaryOf: aBehavior) anySatisfy: [ :method | (method pragmaAt: self boundaryPragma) notNil ]
]

{ #category : #tables }
BoundaryRules class >> tableFromImageFor: someSelectors [
	"tableFromImage restricted to someSelectors (a collection of Symbols): the boundary operations
	among them as every class and then its metaclass in Smalltalk allClasses' order declare them, a
	later declaration of a selector replacing an earlier one, but reading only the methods of those
	selectors, in the classes that define one on either side, instead of every method dictionary of
	the image. Those classes are found in Object withAllSubclasses' order
	(addClassesOf:definingAnyOf:to:) and put in allClasses' order by allClasses' own stable sort by
	name, which orders a subsequence as it orders the whole: sorting every class costs more than the
	rest of the analysis. warningsOf: asks its table for the method's own sends only (specOf:), so
	the table of selectorsSentIn: gives a method's warnings as tableFromImage gives them, in about
	12 ms where tableFromImage takes 0.13 s in a release build (ToolSession's boundaryTableFor:,
	slice WS-E8.2, here since slice WS-K7, which MethodCompiler warningsFor:in: and the browser's
	save share)."
	| table selectors declaring |
	table := Dictionary new.
	someSelectors isEmpty ifTrue: [ ^ table ].
	selectors := someSelectors asArray.
	declaring := OrderedCollection new.
	self addClassesOf: Object definingAnyOf: selectors to: declaring.
	(declaring sorted: [ :a :b | (Behavior nameOf: a) <= (Behavior nameOf: b) ]) do: [ :class |
		self declarationsOf: selectors in: class into: table.
		self declarationsOf: selectors in: (Behavior classOf: class) into: table ].
	^ table
]

{ #category : #tables }
BoundaryRules class >> addClassesOf: aClass definingAnyOf: someSelectors to: aCollection [
	"Add aClass when it or its metaclass defines a method of one of someSelectors (an Array), then,
	depth first, those of its subclasses: Object withAllSubclasses' order. The loops are inlined, so
	a class costs its subclasses Array and makes no block."
	| subclasses |
	((self defines: someSelectors in: aClass) or: [ self defines: someSelectors in: (Behavior classOf: aClass) ])
		ifTrue: [ aCollection add: aClass ].
	subclasses := Behavior subclassesOf: aClass.
	1 to: subclasses size do: [ :index | self addClassesOf: (subclasses at: index) definingAnyOf: someSelectors to: aCollection ]
]

{ #category : #tables }
BoundaryRules class >> defines: someSelectors in: aBehavior [
	"Whether aBehavior itself defines a method of one of someSelectors (an Array)."
	1 to: someSelectors size do: [ :index | (Behavior includesSelector: (someSelectors at: index) in: aBehavior) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #tables }
BoundaryRules class >> declarationsOf: someSelectors in: aBehavior into: aTable [
	"Declare in aTable the boundary operations among someSelectors (an Array) that aBehavior's own
	methods declare (<boundaryBlock:kind:>)."
	1 to: someSelectors size do: [ :index |
		(Behavior methodOf: aBehavior at: (someSelectors at: index)) ifNotNil: [ :method |
			self tableFromPragmas: method into: aTable ] ]
]

{ #category : #tables }
BoundaryRules class >> selectorsSentIn: aMethodNode [
	"The selectors a method's statements and temporaries' initialisers send, its blocks' included,
	the messages of cascades among them: a Set of Symbols — every selector warningsOf: asks its
	table for (site:selector:arguments:), so tableFromImageFor: of it is the table a method needs."
	| selectors |
	selectors := Set new.
	self collectSelectorsOf: aMethodNode into: selectors.
	^ selectors
]

{ #category : #tables }
BoundaryRules class >> collectSelectorsOf: aNode into: aSet [
	"Add the selectors aNode and the nodes under it send to aSet."
	aNode isNil ifTrue: [ ^ self ].
	(aNode isMethodNode or: [ aNode isBlockNode ]) ifTrue: [
		aNode temporaries do: [ :each | self collectSelectorsOf: each initialiser into: aSet ].
		^ aNode statements do: [ :each | self collectSelectorsOf: each into: aSet ] ].
	aNode isSequenceNode ifTrue: [ ^ aNode statements do: [ :each | self collectSelectorsOf: each into: aSet ] ].
	(aNode isReturnNode or: [ aNode isAssignmentNode ]) ifTrue: [ ^ self collectSelectorsOf: aNode value into: aSet ].
	aNode isSendNode ifTrue: [
		aSet add: aNode selector.
		self collectSelectorsOf: aNode receiver into: aSet.
		^ aNode arguments do: [ :each | self collectSelectorsOf: each into: aSet ] ].
	aNode isCascadeNode ifTrue: [
		self collectSelectorsOf: aNode receiver into: aSet.
		^ aNode messages do: [ :each | self collectSelectorsOf: each into: aSet ] ].
	aNode isBraceArrayNode ifTrue: [ ^ aNode elements do: [ :each | self collectSelectorsOf: each into: aSet ] ]
]

{ #category : #tables }
BoundaryRules class >> shareableTable: aDictionary [
	"The table as a value the callbacks of a parallel operation may capture (ADR-021 B.5; slice
	WS-B6.3): a read-only Array of read-only { selector. { position. kind } } pairs, which
	warningsOf: takes wherever it takes the Dictionary."
	| pairs |
	pairs := OrderedCollection new.
	aDictionary keysAndValuesDo: [ :selector :spec |
		pairs add: (Array with: selector with: spec asArray asReadOnlyCopy) asReadOnlyCopy ].
	^ pairs asArray asReadOnlyCopy
]

{ #category : #checking }
BoundaryRules class >> warningsOf: aMethodNode model: aMethodModel scope: aScopeAnalyser table: aDictionary [
	"The warnings of a method compiled for the class context, an Array of BoundaryWarnings."
	^ self warningsOf: aMethodNode model: aMethodModel table: aDictionary receiverKind: aScopeAnalyser receiverKind className: aScopeAnalyser className instanceVariables: aScopeAnalyser instanceVariables
]

{ #category : #checking }
BoundaryRules class >> warningsOf: aMethodNode model: aMethodModel table: aDictionary receiverKind: aKind className: aClassName instanceVariables: anArray [
	"The warnings of a compiled method or doit (boundaries::method_warnings, doit_warnings): none
	for an empty table or a method declaring <expectsBoundaryRejection>."
	aDictionary isEmpty ifTrue: [ ^ Array new: 0 ].
	(aMethodNode isMethodNode and: [ aMethodNode pragmas anySatisfy: [ :each | each selector == self silencingPragma ] ]) ifTrue: [ ^ Array new: 0 ].
	^ (self new setTable: aDictionary receiverKind: aKind className: aClassName instanceVariables: anArray) check: aMethodNode model: aMethodModel
]

{ #category : #checking }
BoundaryRules class >> receiverKindOf: aBehavior [
	"What self is in a method of aBehavior (ReceiverKind::of_chain)."
	^ (ScopeAnalyser for: aBehavior) receiverKind
]

{ #category : #initialization }
BoundaryRules >> setTable: aDictionary receiverKind: aKind className: aClassName instanceVariables: anArray [
	table := aDictionary.
	receiverKind := aKind.
	className := aClassName.
	instanceVariables := anArray
]

{ #category : #checking }
BoundaryRules >> check: aNode model: aMethodModel [
	"Every block literal sent to a boundary operation in the method or doit, as the Rust Checker
	walks it: the temporaries' initialisers, then the statements."
	declared := Set new.
	aNode isMethodNode ifTrue: [ aNode arguments do: [ :each | declared add: each name ] ].
	self collectDeclared: aNode temporaries statements: aNode statements.
	blocks := Dictionary new.
	self collectBlocksIn: aMethodModel literals.
	warnings := OrderedCollection new.
	aNode temporaries do: [ :each | each initialiser isNil ifFalse: [ self expression: each initialiser ] ].
	self statements: aNode statements.
	^ warnings asArray
]

{ #category : #collecting }
BoundaryRules >> collectDeclared: temporaryNodes statements: statementNodes [
	"Every name the method declares (arguments, temporaries, block parameters and temporaries):
	a shadowed instance variable is not reported."
	temporaryNodes do: [ :each |
		declared add: each name.
		each initialiser isNil ifFalse: [ self declaredIn: each initialiser ] ].
	statementNodes do: [ :each | self declaredIn: (self valueOf: each) ]
]

{ #category : #collecting }
BoundaryRules >> declaredIn: aNode [
	self visit: aNode do: [ :each |
		each isBlockNode ifTrue: [
			each arguments do: [ :argument | declared add: argument name ].
			each temporaries do: [ :temporary | declared add: temporary name ] ] ]
]

{ #category : #collecting }
BoundaryRules >> collectBlocksIn: literalValues [
	"Every BlockModel of a literal frame, nested ones included, by source span."
	literalValues do: [ :each |
		(each isKindOf: BlockModel) ifTrue: [
			blocks at: (self spanKeyFrom: each sourceStart to: each sourceEnd) put: each.
			self collectBlocksIn: each literals ] ]
]

{ #category : #collecting }
BoundaryRules >> spanKeyFrom: aStart to: anEnd [
	^ (aStart bitShift: 24) + anEnd
]

{ #category : #walking }
BoundaryRules >> valueOf: aStatement [
	^ aStatement isReturnNode ifTrue: [ aStatement value ] ifFalse: [ aStatement ]
]

{ #category : #walking }
BoundaryRules >> visit: aNode do: aBlock [
	"aBlock on the node and every expression inside it, blocks included (boundaries::visit)."
	aBlock value: aNode.
	(aNode isLiteralNode or: [ aNode isLiteralArrayNode or: [ aNode isVariableNode ] ]) ifTrue: [ ^ self ].
	aNode isAssignmentNode ifTrue: [ ^ self visit: aNode value do: aBlock ].
	aNode isSendNode ifTrue: [
		aNode isCascadeMessage ifFalse: [ self visit: aNode receiver do: aBlock ].
		^ aNode arguments do: [ :each | self visit: each do: aBlock ] ].
	aNode isCascadeNode ifTrue: [
		self visit: aNode receiver do: aBlock.
		^ aNode messages do: [ :message | message arguments do: [ :each | self visit: each do: aBlock ] ] ].
	aNode isBlockNode ifTrue: [
		aNode temporaries do: [ :each | each initialiser isNil ifFalse: [ self visit: each initialiser do: aBlock ] ].
		^ aNode statements do: [ :each | self visit: (self valueOf: each) do: aBlock ] ].
	aNode isBraceArrayNode ifTrue: [ ^ aNode elements do: [ :each | self visit: (self valueOf: each) do: aBlock ] ].
	aNode isReturnNode ifTrue: [ ^ self visit: aNode value do: aBlock ]
]

{ #category : #walking }
BoundaryRules >> statements: statementNodes [
	statementNodes do: [ :each | self expression: (self valueOf: each) ]
]

{ #category : #walking }
BoundaryRules >> expression: aNode [
	"The Checker's walk: every send is a site, in source order."
	(aNode isLiteralNode or: [ aNode isLiteralArrayNode or: [ aNode isVariableNode ] ]) ifTrue: [ ^ self ].
	aNode isAssignmentNode ifTrue: [ ^ self expression: aNode value ].
	aNode isSendNode ifTrue: [
		self site: aNode receiver selector: aNode selector arguments: aNode arguments.
		self expression: aNode receiver.
		^ aNode arguments do: [ :each | self expression: each ] ].
	aNode isCascadeNode ifTrue: [
		self expression: aNode receiver.
		^ aNode messages do: [ :message |
			self site: aNode receiver selector: message selector arguments: message arguments.
			message arguments do: [ :each | self expression: each ] ] ].
	aNode isBlockNode ifTrue: [
		aNode temporaries do: [ :each | each initialiser isNil ifFalse: [ self expression: each initialiser ] ].
		^ self statements: aNode statements ].
	aNode isBraceArrayNode ifTrue: [ ^ self statements: aNode elements ].
	aNode isReturnNode ifTrue: [ ^ self expression: aNode value ]
]

{ #category : #walking }
BoundaryRules >> site: aReceiverNode selector: aSelector arguments: argumentNodes [
	"One message: when its selector is a boundary operation, the operand in the declared
	position is checked (a block literal, or each block literal of a brace array)."
	| spec operand keywords plan |
	spec := self specOf: aSelector.
	spec isNil ifTrue: [ ^ self ].
	operand := (spec at: 1) = 0
		ifTrue: [ aReceiverNode ]
		ifFalse: [ (spec at: 1) > argumentNodes size ifTrue: [ ^ self ] ifFalse: [ argumentNodes at: (spec at: 1) ] ].
	keywords := PragmaModel keywordPartsOf: aSelector.
	plan := (aSelector asString last = $: and: [ keywords size = argumentNodes size ])
		ifTrue: [ (self underIndexOf: keywords) ifNil: [ nil ] ifNotNil: [ :index | argumentNodes at: index ] ]
		ifFalse: [ nil ].
	operand isBlockNode ifTrue: [ ^ self block: operand selector: aSelector kind: (spec at: 2) plan: plan ].
	operand isBraceArrayNode ifTrue: [
		operand elements do: [ :each |
			(self valueOf: each) isBlockNode ifTrue: [ self block: (self valueOf: each) selector: aSelector kind: (spec at: 2) plan: plan ] ] ]
]

{ #category : #walking }
BoundaryRules >> specOf: aSelector [
	"The { position. kind } the table declares for aSelector, or nil: the table is a Dictionary
	(tableFromImage, declare:position:kind:in:) or its shareable form (shareableTable:)."
	(table isKindOf: Dictionary) ifTrue: [ ^ table at: aSelector ifAbsent: [ nil ] ].
	table do: [ :pair | (pair at: 1) == aSelector ifTrue: [ ^ pair at: 2 ] ].
	^ nil
]

{ #category : #walking }
BoundaryRules >> underIndexOf: keywordParts [
	"The 1-based keyword part that takes the under: plan (plans::under_index): a trailing under:
	after another part, or a single xUnder: keyword; a private selector has none."
	| last |
	(keywordParts first beginsWith: 'private') ifTrue: [ ^ nil ].
	last := keywordParts size.
	((keywordParts at: last) = 'under:' and: [ last > 1 ]) ifTrue: [ ^ last ].
	(last = 1 and: [ keywordParts first size > 'Under:' size and: [ keywordParts first endsWith: 'Under:' ] ]) ifTrue: [ ^ 1 ].
	^ nil
]

{ #category : #walking }
BoundaryRules >> literalNamesOf: aPlanNode [
	"The names a literal plan snapshots — a literal Symbol array, or CapturePlan snapshotting: of
	one —, or nil for a plan the compiler cannot read (plans::literal_names)."
	| array |
	array := (aPlanNode isSendNode and: [ aPlanNode selector == #snapshotting: and: [ aPlanNode receiver isVariableNamed: #CapturePlan ] ])
		ifTrue: [ aPlanNode arguments first ]
		ifFalse: [ aPlanNode ].
	array isLiteralArrayNode ifFalse: [ ^ nil ].
	(array elements allSatisfy: [ :each | each isLiteralNode and: [ each kind == #symbol ] ]) ifFalse: [ ^ nil ].
	^ array elements collect: [ :each | each value ]
]

{ #category : #checking }
BoundaryRules >> block: aBlockNode selector: aSelector kind: aKind plan: aPlanOrNil [
	"The two checks on one block literal (Checker::block)."
	| compiled entries snapshots capturesSelf lendable |
	compiled := blocks at: (self spanKeyFrom: aBlockNode start to: aBlockNode end) ifAbsent: [ ^ self ].
	entries := compiled manifest entries.
	snapshots := aPlanOrNil isNil ifTrue: [ #() ] ifFalse: [ self literalNamesOf: aPlanOrNil ].
	snapshots isNil ifFalse: [
		| cells |
		cells := self dedup: ((entries select: [ :each | (each at: 2) == #mutableCell and: [ (snapshots includes: (each at: 1)) not ] ]) collect: [ :each | each at: 1 ]).
		cells isEmpty ifFalse: [
			warnings add: (BoundaryWarning start: aBlockNode start end: aBlockNode end selector: aSelector check: #mutableCells names: cells message: (self cellsMessage: aSelector cells: cells)) ] ].
	capturesSelf := entries anySatisfy: [ :each | (each at: 2) == #self ].
	lendable := aKind == #structured and: [ aPlanOrNil notNil ].
	(capturesSelf and: [ receiverKind == #owned and: [ lendable not ] ]) ifTrue: [
		| through |
		through := self instanceVariablesIn: aBlockNode.
		warnings add: (BoundaryWarning start: aBlockNode start end: aBlockNode end selector: aSelector check: #selfReference names: through message: (self selfMessage: aSelector kind: aKind through: through)) ]
]

{ #category : #checking }
BoundaryRules >> dedup: aCollection [
	"Consecutive equal names removed (Vec::dedup)."
	| out |
	out := OrderedCollection new.
	aCollection do: [ :each | (out notEmpty and: [ out last == each ]) ifFalse: [ out add: each ] ].
	^ out asArray
]

{ #category : #checking }
BoundaryRules >> instanceVariablesIn: aBlockNode [
	"The instance variables the block (nested blocks included) uses, in order of first use,
	leaving out names the method declares as well."
	| names |
	names := OrderedCollection new.
	self visit: aBlockNode do: [ :each |
		| name |
		name := each isVariableNode ifTrue: [ each name ] ifFalse: [ each isAssignmentNode ifTrue: [ each variable name ] ifFalse: [ nil ] ].
		(name notNil and: [ (instanceVariables includes: name) and: [ (declared includes: name) not and: [ (names includes: name) not ] ] ])
			ifTrue: [ names add: name ] ].
	^ names asArray
]

{ #category : #messages }
BoundaryRules >> joined: names [
	"a, a and b, a, b and c."
	names isEmpty ifTrue: [ ^ '' ].
	names size = 1 ifTrue: [ ^ names first asString ].
	^ [ :builder |
		(names copyFrom: 1 to: names size - 1) do: [ :each | builder nextPutAll: each asString ] separatedBy: [ builder nextPutAll: ', ' ].
		builder nextPutAll: ' and '; nextPutAll: names last asString.
		builder contents ] value: StringBuilder new
]

{ #category : #messages }
BoundaryRules >> articleFor: aName [
	^ ('AEIOU' includes: aName asString first) ifTrue: [ 'an' ] ifFalse: [ 'a' ]
]

{ #category : #messages }
BoundaryRules >> cellsMessage: aSelector cells: names [
	| noun pronoun |
	noun := names size = 1 ifTrue: [ 'cell' ] ifFalse: [ 'cells' ].
	pronoun := names size = 1 ifTrue: [ 'it' ] ifFalse: [ 'them' ].
	^ 'the block of #' , aSelector asString , ' captures the var ' , noun , ' ' , (self joined: names)
		, ' without a snapshot (InvalidCapture at run time): name ' , pronoun , ' in the operation''s under: plan (#('
		, ([ :builder | names do: [ :each | builder nextPutAll: each asString ] separatedBy: [ builder space ]. builder contents ] value: StringBuilder new)
		, ')), or bind the value to a temporary before the block'
]

{ #category : #messages }
BoundaryRules >> selfMessage: aSelector kind: aKind through: names [
	| reached instead |
	reached := names isEmpty ifTrue: [ '' ] ifFalse: [ ' (through ' , (self joined: names) , ')' ].
	instead := aKind == #independent
		ifTrue: [ 'bind the values the block needs to temporaries before it, or make ' , className asString , ' an actor and send it requests (inside a turn, capture Actor current rather than self)' ]
		ifFalse: [ 'bind the values the block needs to temporaries before the operation, or lend the receiver''s state with an under: plan (BorrowRequest readOnly: aFootprint of its region)' ].
	^ 'the block of #' , aSelector asString , ' captures self' , reached , '; ' , (self articleFor: className) , ' ' , className asString
		, ' owned by a process or an actor cannot cross the boundary (BoundaryViolation at run time): ' , instead
]
