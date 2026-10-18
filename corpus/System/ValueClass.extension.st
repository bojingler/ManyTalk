Extension { #name : #ValueClass }

{ #category : #'*System' }
ValueClass class >> named: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil [
	"Validate and establish a complete value descriptor and a fresh concrete subclass of
	ValueObject (§1.7.1, §1.9.2; ValueClass class >> primNamed:fields:equalityKey:constraints:):
	InvalidDeclaration when the declaration is invalid, before anything exists; forbidden inside
	a transaction (code modification, §28.3). The new class is announced to SystemChangeNotifier
	as #classDeclared (ADR-017 J) and answered, not bound."
	| class |
	class := self primNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil.
	SystemChangeNotifier notify: (SystemChange kind: #classDeclared behavior: class selector: nil).
	^ class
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
	| class |
	class := self primNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil exportProjection: aProjectionOrNil.
	SystemChangeNotifier notify: (SystemChange kind: #classDeclared behavior: class selector: nil).
	^ class
]
