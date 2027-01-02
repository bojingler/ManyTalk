Extension { #name : #ValueClass }

{ #category : #'*System' }
ValueClass class >> named: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil [
	"Validate and establish a complete value descriptor and a fresh concrete subclass of
	ValueObject (§1.7.1, §1.9.2; ValueClass class >> primNamed:fields:equalityKey:constraints:,
	which announces): InvalidDeclaration when the declaration is invalid, before anything exists;
	forbidden inside a transaction (code modification, §28.3). The new class is announced to
	SystemChangeNotifier as #classDeclared (ADR-017 J) and answered, not bound."
	^ self primNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil
]

{ #category : #'*System' }
ValueClass class >> named: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil exportProjection: aProjectionOrNil [
	"As named:fields:equalityKey:constraints:, establishing the class's export projection with it
	(ADR-016 §3), the run-time form of the header's #exportProjection:

		ValueClass named: #Report fields: #(label items) equalityKey: #(label) constraints: nil
			exportProjection: { #fields -> { #label -> #immutableText. #items -> #projection }. #limits -> { #depth -> 4 } }

	The projection is validated completely before anything is created — every field one of the
	class's fields named once, every kind supported, every limit known, named once and in range,
	no other key — otherwise InvalidDeclaration is signalled and no class exists. The new class is
	announced to SystemChangeNotifier as #classDeclared."
	^ self primNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil exportProjection: aProjectionOrNil
]

{ #category : #'*System' }
ValueClass class >> primNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil [
	"Declare the value class (ValueClass class >> privateNamed:fields:equalityKey:constraints:, the
	primitive method, says what it validates) and announce it to SystemChangeNotifier as
	#classDeclared — since slice WS-MV1 the primitive's own selector announces (ADR-035 K.2, J.9).
	Answers the class, not bound. Since slice WS-MV3b (ADR-035 K.4 item 6) a workspace's
	evaluation is refused with CodeChangeConflict, before anything exists, when aSymbol names a
	class or a global another writer changed last (SystemChangeNotifier
	conflictOfEvaluationForName:methods:)."
	(SystemChangeNotifier conflictOfEvaluationForName: aSymbol methods: true) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	^ SystemChangeNotifier changing: 1 during: [ | before class |
		before := RuntimeDiagnostics codeModificationEpoch.
		class := self privateNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil.
		SystemChangeNotifier notify: (SystemChange kind: #classDeclared ofClass: class since: before advances: 1).
		class ]
]

{ #category : #'*System' }
ValueClass class >> primNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil exportProjection: aProjectionOrNil [
	"As primNamed:fields:equalityKey:constraints:, with the class's export projection (ValueClass
	class >> privateNamed:fields:equalityKey:constraints:exportProjection:); announced as
	#classDeclared (slice WS-MV1)."
	(SystemChangeNotifier conflictOfEvaluationForName: aSymbol methods: true) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	^ SystemChangeNotifier changing: 1 during: [ | before class |
		before := RuntimeDiagnostics codeModificationEpoch.
		class := self privateNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil exportProjection: aProjectionOrNil.
		SystemChangeNotifier notify: (SystemChange kind: #classDeclared ofClass: class since: before advances: 1).
		class ]
]
