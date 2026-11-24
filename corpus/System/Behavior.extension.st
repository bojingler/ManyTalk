Extension { #name : #Behavior }

{ #category : #'*System' }
Behavior >> addSelector: aSymbol withMethod: aCompiledMethod [
	"Install aCompiledMethod under aSymbol (§28.3): primAddSelector:withMethod:, which announces
	the change — the public selector of standard Smalltalk, kept as its alias."
	self primAddSelector: aSymbol withMethod: aCompiledMethod
]

{ #category : #'*System' }
Behavior >> primAddSelector: aSymbol withMethod: aCompiledMethod [
	"Install aCompiledMethod under aSymbol (§28.3; the primitive method privateAddSelector:withMethod:):
	rejected with InvalidArgument unless the receiver is the class aCompiledMethod was compiled
	for or a subclass of it (D141), with ProtectedSemanticsError when aSymbol is a protected
	semantic operation of a value class and with TransactionEffectError inside a transaction,
	before any effect and any announcement. Once
	installed, the change is announced to SystemChangeNotifier (ADR-014 §5, ADR-017 J) as
	#methodAdded, or #methodChanged when the selector had a method; the record names the method
	installed (ADR-035 J.9, slice WS-MC1a) and, since slice WS-MV1 (ADR-035 K.2: every code change
	announces itself, J.9's boundary moved here from addSelector:withMethod:), the method it
	replaced and the epoch before, so that the dependency registry matches what either sent or
	referenced and the notifier counts the epoch it covers. Since the review of slice WS-MV3 (M1;
	ADR-035 K.4 item 6) a workspace's evaluation or test run is refused with CodeChangeConflict,
	before any effect, when the method's latest change was another writer's
	(SystemChangeNotifier conflictOfEvaluationIn:selector:): it saves through save_method, which
	asks the user."
	| previous before |
	(SystemChangeNotifier conflictOfEvaluationIn: self selector: aSymbol) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	previous := self compiledMethodAt: aSymbol ifAbsent: [ nil ].
	before := RuntimeDiagnostics codeModificationEpoch.
	self privateAddSelector: aSymbol withMethod: aCompiledMethod.
	SystemChangeNotifier notify: (SystemChange
		installed: aCompiledMethod
		in: self
		selector: aSymbol
		replacing: previous
		since: before)
]

{ #category : #'*System' }
Behavior >> removeSelector: aSymbol [
	"Remove the method installed under aSymbol (§28.3): primRemoveSelector:, which announces the
	change — the public selector of standard Smalltalk, kept as its alias."
	self primRemoveSelector: aSymbol
]

{ #category : #'*System' }
Behavior >> primRemoveSelector: aSymbol [
	"Remove the method installed under aSymbol (§28.3; the primitive method privateRemoveSelector:),
	KeyNotFound when there is none; once removed, the change is announced to SystemChangeNotifier
	as #methodRemoved (ADR-017 J), naming the method removed (slice WS-MV1). A workspace's
	evaluation or test run is refused with CodeChangeConflict when another writer changed the
	method last (the review of slice WS-MV3, M1)."
	| previous before |
	(SystemChangeNotifier conflictOfEvaluationIn: self selector: aSymbol) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	previous := self compiledMethodAt: aSymbol ifAbsent: [ nil ].
	before := RuntimeDiagnostics codeModificationEpoch.
	self privateRemoveSelector: aSymbol.
	SystemChangeNotifier notify: (SystemChange removed: previous from: self selector: aSymbol since: before)
]

{ #category : #'*System' }
Behavior class >> primDefine: aClassDefinition [
	"Define a class of any kind from a whole ClassDefinition (Behavior privateDefine:, the
	primitive method, says what it takes and refuses; ADR-021 C.3, C.8) and announce it to
	SystemChangeNotifier as #classDeclared — a class that exists, unbound and unsealed (slice
	WS-MV1; ADR-035 K.2). Answers the class. PackageManager's sequences call privateDefine: and
	announce their own record once the class is bound."
	| before class |
	before := RuntimeDiagnostics codeModificationEpoch.
	class := self privateDefine: aClassDefinition.
	SystemChangeNotifier notify: (SystemChange kind: #classDeclared ofClass: class since: before advances: 1).
	^ class
]
