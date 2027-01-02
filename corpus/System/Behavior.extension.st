Extension { #name : #Behavior }

{ #category : #'*System' }
Behavior >> addSelector: aSymbol withMethod: aCompiledMethod [
	"Install aCompiledMethod under aSymbol (§28.3): primAddSelector:withMethod:, which announces
	the change — the public selector of standard Smalltalk, kept as its alias."
	self primAddSelector: aSymbol withMethod: aCompiledMethod
]

{ #category : #'*System' }
Behavior >> primAddSelector: aSymbol withMethod: aCompiledMethod [
	"Install aCompiledMethod under aSymbol and announce it: since slice WS-K44 Behavior class >>
	in:addSelector:withMethod:, the one install point, which the tools call without a message to
	the class and which says what is refused and announced."
	Behavior in: self addSelector: aSymbol withMethod: aCompiledMethod
]

{ #category : #'*System' }
Behavior class >> in: aBehavior addSelector: aSymbol withMethod: aCompiledMethod [
	"Install aCompiledMethod under aSymbol in aBehavior (§28.3; the primitive method
	privateIn:addSelector:withMethod:, which runs privateAddSelector:withMethod:'s row on aBehavior
	without a message to it): rejected with InvalidArgument unless aBehavior is the class
	aCompiledMethod was compiled for or a subclass of it (D141), with ProtectedSemanticsError when
	aSymbol is ==, ~~, ~= or identityHash, in any class, or = or hash in Object or a class of the
	value branch (§1.7.4), and with TransactionEffectError inside a transaction, before any effect and any announcement. Once installed, the change is
	announced to SystemChangeNotifier (ADR-014 §5, ADR-017 J) as #methodAdded, or #methodChanged
	when the selector had a method; the record names the method installed (ADR-035 J.9, slice
	WS-MC1a) and, since slice WS-MV1 (ADR-035 K.2: every code change announces itself, J.9's
	boundary moved here from addSelector:withMethod:), the method it replaced and the epoch before,
	so that the dependency registry matches what either sent or referenced and the notifier counts
	the epoch it covers. Since the review of slice WS-MV3 (M1; ADR-035 K.4 item 6) a workspace's
	evaluation or test run is refused with CodeChangeConflict, before any effect, when the method's
	latest change was another writer's (SystemChangeNotifier conflictOfEvaluationIn:selector:): it
	saves through save_method, which asks the user. Since slice WS-K44 this is the body of the
	instance-side primAddSelector:withMethod: and addSelector:withMethod:, and every read of
	aBehavior goes through Behavior's readers (methodOf:at:), so that a class-side override of any
	of them changes neither what is installed nor what is announced."
	| previous |
	(SystemChangeNotifier conflictOfEvaluationIn: aBehavior selector: aSymbol) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	previous := self methodOf: aBehavior at: aSymbol.
	SystemChangeNotifier changing: 1 during: [ | before |
		before := RuntimeDiagnostics codeModificationEpoch.
		self privateIn: aBehavior addSelector: aSymbol withMethod: aCompiledMethod.
		SystemChangeNotifier notify: (SystemChange
			installed: aCompiledMethod
			in: aBehavior
			selector: aSymbol
			replacing: previous
			since: before) ]
]

{ #category : #'*System' }
Behavior >> removeSelector: aSymbol [
	"Remove the method installed under aSymbol (§28.3): primRemoveSelector:, which announces the
	change — the public selector of standard Smalltalk, kept as its alias."
	self primRemoveSelector: aSymbol
]

{ #category : #'*System' }
Behavior >> primRemoveSelector: aSymbol [
	"Remove the method installed under aSymbol and announce it: since slice WS-K44 Behavior class >>
	in:removeSelector:, which the tools call without a message to the class."
	Behavior in: self removeSelector: aSymbol
]

{ #category : #'*System' }
Behavior class >> in: aBehavior removeSelector: aSymbol [
	"Remove the method aBehavior has under aSymbol (§28.3; the primitive method
	privateIn:removeSelector:, privateRemoveSelector:'s row run on aBehavior without a message to
	it), KeyNotFound when there is none; once removed, the change is announced to
	SystemChangeNotifier as #methodRemoved (ADR-017 J), naming the method removed (slice WS-MV1). A
	workspace's evaluation or test run is refused with CodeChangeConflict when another writer
	changed the method last (the review of slice WS-MV3, M1). Since slice WS-K44 the body of the
	instance-side primRemoveSelector: and removeSelector:."
	| previous |
	(SystemChangeNotifier conflictOfEvaluationIn: aBehavior selector: aSymbol) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	previous := self methodOf: aBehavior at: aSymbol.
	SystemChangeNotifier changing: 1 during: [ | before |
		before := RuntimeDiagnostics codeModificationEpoch.
		self privateIn: aBehavior removeSelector: aSymbol.
		SystemChangeNotifier notify: (SystemChange removed: previous from: aBehavior selector: aSymbol since: before) ]
]

{ #category : #'*System' }
Behavior class >> primDefine: aClassDefinition [
	"Define a class of any kind from a whole ClassDefinition (Behavior privateDefine:, the
	primitive method, says what it takes and refuses; ADR-021 C.3, C.8) and announce it to
	SystemChangeNotifier as #classDeclared — a class that exists, unbound and unsealed (slice
	WS-MV1; ADR-035 K.2). Answers the class. PackageManager's sequences call privateDefine: and
	announce their own record once the class is bound. Since slice WS-MV3b (ADR-035 K.4 item 6)
	a workspace's evaluation or test run is refused with CodeChangeConflict, before any effect,
	when the definition's name is bound to a class another writer changed last, or one of whose
	methods another writer changed last — the first step of a new version over theirs
	(SystemChangeNotifier conflictOfEvaluationForName:methods:)."
	(self nameInDefinition: aClassDefinition) ifNotNil: [ :name |
		(SystemChangeNotifier conflictOfEvaluationForName: name methods: true) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ] ].
	^ SystemChangeNotifier changing: 1 during: [ | before class |
		before := RuntimeDiagnostics codeModificationEpoch.
		class := self privateDefine: aClassDefinition.
		SystemChangeNotifier notify: (SystemChange kind: #classDeclared ofClass: class since: before advances: 1).
		class ]
]

{ #category : #'*System' }
Behavior class >> primReshape: aLayoutChange [
	"Change the instance variables of classes whose instances exist (Behavior privateReshape:, the
	primitive method, says what it takes and refuses; §28.3) and announce it to
	SystemChangeNotifier: a #classChanged for each class whose header changes, with the properties that
	do, #instanceVariables for one of #classes and what its pairs say for one of #update; then the
	record of each method, as of one that is installed by itself. The first record is for the one
	advance of the epoch, the others for none. A change with #check announces nothing, for it changes
	nothing. Answers what the primitive answers. A workspace's evaluation or test run is refused with
	CodeChangeConflict, before any effect, when another writer changed one of the classes or of their
	methods last (SystemChangeNotifier conflictOfEvaluationForName:methods:), and when it takes values
	from objects (lossesOfEvaluationIn:)."
	| methods headers |
	(self classesInLayoutChange: aLayoutChange) do: [ :each |
		(SystemChangeNotifier conflictOfEvaluationForName: (self nameOf: each) methods: true) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ] ].
	(self lossesOfEvaluationIn: aLayoutChange) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	"Nobody would hear of a change whose records fail. So what they say is read before the event, but for the new methods, which are made in it; and the event is refused where the heap would not keep room for them."
	methods := self methodsInLayoutChange: aLayoutChange.
	headers := self headersInLayoutChange: aLayoutChange.
	^ SystemChangeNotifier changing: 1 during: [ | before answer records |
		before := RuntimeDiagnostics codeModificationEpoch.
		answer := self privateReshape: aLayoutChange.
		RuntimeDiagnostics codeModificationEpoch = before ifTrue: [ ^ answer ].
		records := OrderedCollection new.
		headers do: [ :each |
			records add: [ :since :advances | SystemChange changeOfClass: (each at: 1) properties: (each at: 2) lists: #() since: since advances: advances ] ].
		methods do: [ :each |
			records add: [ :since :advances |
				SystemChange
					installed: (self methodOf: (each at: 1) at: (each at: 2))
					in: (each at: 1)
					selector: (each at: 2)
					replacing: (each at: 3)
					since: since
					advances: advances ] ].
		records doWithIndex: [ :each :index |
			SystemChangeNotifier notify: (index = 1 ifTrue: [ each value: before value: 1 ] ifFalse: [ each value: before + 1 value: 0 ]) ].
		answer ]
]

{ #category : #'*System' }
Behavior class >> lossesOfEvaluationIn: aLayoutChange [
	"Why a workspace's evaluation or test run may not make a layout change (primReshape:), or nil: it
	would take values from objects, for which define_class asks the user (§28.3, D274; as PackageManager
	lossesOfEvaluation: refuses a ClassUpdate), whatever the change says in #agreed. Where a variable
	goes, the event itself counts who has a value in it, as far as its last check (#check)."
	| goes rows losers |
	ChangeJournal isWorkspaceEvaluation ifFalse: [ ^ nil ].
	goes := (self entriesOf: #(#classes) in: aLayoutChange) anySatisfy: [ :each |
		each size > 1 and: [ (each at: 2) isArray and: [ (self isClass: (each at: 1)) and: [
			((PackageManager instanceVariablesOf: (each at: 1)) allSatisfy: [ :name | (each at: 2) includes: name ]) not ] ] ] ].
	goes ifFalse: [ ^ nil ].
	rows := self privateReshape: ((aLayoutChange reject: [ :each | ((each isKindOf: Association) ifTrue: [ each key ] ifFalse: [ each at: 1 ]) == #check ]) copyWith: #check -> true).
	losers := rows select: [ :each | (each at: 4) anySatisfy: [ :count | count > 0 ] ].
	losers isEmpty ifTrue: [ ^ nil ].
	^ 'an evaluation or a test run in an MCP workspace takes no values from objects that exist: objects of ', (VariableChanges textOfNames: (losers collect: [ :each | self nameOf: (each at: 1) ])), ' have a value in a variable that goes. Change the header with define_class, which asks the user whether they may go'
]

{ #category : #'*System' }
Behavior class >> headersInLayoutChange: aLayoutChange [
	"The classes whose headers a layout change (privateReshape:) changes, each once: { class. the
	properties that change, in the words of PackageManager classifiedProperties }."
	| headers note |
	headers := OrderedCollection new.
	note := [ :class :properties |
		| known |
		known := headers detect: [ :each | (each at: 1) == class ] ifNone: [ nil ].
		known == nil
			ifTrue: [ headers add: { class. properties } ]
			ifFalse: [ known at: 2 put: (known at: 2) , (properties reject: [ :each | (known at: 2) includes: each ]) ] ].
	(self entriesOf: #(#classes) in: aLayoutChange) do: [ :each | note value: (each at: 1) value: #(#instanceVariables) ].
	(self entriesOf: #(#update) in: aLayoutChange) do: [ :each |
		note value: (each at: 1) value: ((each at: 2) collect: [ :pair |
			| key |
			key := (pair isKindOf: Association) ifTrue: [ pair key ] ifFalse: [ pair at: 1 ].
			key == #classVars ifTrue: [ #classVariables ] ifFalse: [ key ] ]) asArray ].
	^ headers
]

{ #category : #'*System' }
Behavior class >> methodsInLayoutChange: aLayoutChange [
	"The methods that come with a layout change (privateReshape:): { class or metaclass. selector. the
	method there now, or nil }. An entry of another shape, which the primitive refuses, is left out."
	^ ((self entriesOf: #(#methods) in: aLayoutChange)
		select: [ :each | each size > 1 and: [ ((each at: 2) isKindOf: MethodModel) and: [ (self isClass: (each at: 1)) or: [ self isMeta: (each at: 1) ] ] ] ])
		collect: [ :each | { each at: 1. (each at: 2) selector. self methodOf: (each at: 1) at: (each at: 2) selector } ]
]

{ #category : #'*System' }
Behavior class >> entriesOf: someKeys in: aLayoutChange [
	"The entries that lie in the parts someKeys of a layout change (privateReshape:), whose pairs are Associations or Arrays. What has another shape is left out: the primitive refuses it."
	| entries |
	entries := OrderedCollection new.
	aLayoutChange isArray ifFalse: [ ^ entries ].
	aLayoutChange do: [ :each |
		| pair |
		pair := (each isKindOf: Association) ifTrue: [ { each key. each value } ] ifFalse: [ each ].
		(pair isArray and: [ pair size = 2 and: [ (someKeys includes: (pair at: 1)) and: [ (pair at: 2) isArray ] ] ]) ifTrue: [
			(pair at: 2) do: [ :entry | (entry isArray and: [ entry isEmpty not ]) ifTrue: [ entries add: entry ] ] ] ].
	^ entries
]

{ #category : #'*System' }
Behavior class >> classesInLayoutChange: aLayoutChange [
	"The classes that a layout change (privateReshape:) names in #classes, #update and #methods, each
	once, a class for its class side too. What is none is left out: the primitive refuses an argument
	of another shape."
	| classes |
	classes := OrderedCollection new.
	(self entriesOf: #(#classes #update #methods) in: aLayoutChange) do: [ :entry |
		| named |
		named := entry at: 1.
		((self isClass: named) or: [ self isMeta: named ]) ifTrue: [
			(classes includes: (self instanceSideOf: named)) ifFalse: [ classes add: (self instanceSideOf: named) ] ] ].
	^ classes
]

{ #category : #'*System' }
Behavior class >> nameInDefinition: aClassDefinition [
	"The #name a ClassDefinition — key -> value Associations or { key. value } pairs — gives, as a Symbol, or nil (slice WS-MV3b: the name an evaluation's declaration would take)."
	aClassDefinition isArray ifFalse: [ ^ nil ].
	aClassDefinition do: [ :each |
		(each isKindOf: Association)
			ifTrue: [ each key == #name ifTrue: [ ^ (each value isKindOf: String) ifTrue: [ each value asSymbol ] ifFalse: [ nil ] ] ]
			ifFalse: [ (each isArray and: [ each size = 2 and: [ (each at: 1) == #name ] ]) ifTrue: [
				^ ((each at: 2) isKindOf: String) ifTrue: [ (each at: 2) asSymbol ] ifFalse: [ nil ] ] ] ].
	^ nil
]
