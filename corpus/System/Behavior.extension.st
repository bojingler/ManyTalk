Extension { #name : #Behavior }

{ #category : #'*System' }
Behavior >> addSelector: aSymbol withMethod: aCompiledMethod [
	"Install aCompiledMethod under aSymbol (§28.3; Behavior >> primAddSelector:withMethod:):
	rejected with ProtectedSemanticsError when aSymbol is a protected semantic operation of a
	value class and with TransactionEffectError inside a transaction, before any effect. Once
	installed, the change is announced to SystemChangeNotifier (ADR-014 §5, ADR-017 J) as
	#methodAdded, or #methodChanged when the selector had a method."
	| kind |
	kind := (self includesSelector: aSymbol) ifTrue: [ #methodChanged ] ifFalse: [ #methodAdded ].
	self primAddSelector: aSymbol withMethod: aCompiledMethod.
	SystemChangeNotifier notify: (SystemChange kind: kind behavior: self selector: aSymbol)
]

{ #category : #'*System' }
Behavior >> removeSelector: aSymbol [
	"Remove the method installed under aSymbol (§28.3; Behavior >> primRemoveSelector:),
	KeyNotFound when there is none; once removed, the change is announced to
	SystemChangeNotifier as #methodRemoved (ADR-017 J)."
	self primRemoveSelector: aSymbol.
	SystemChangeNotifier notify: (SystemChange kind: #methodRemoved behavior: self selector: aSymbol)
]
