Extension { #name : #Behavior }

{ #category : #'*System' }
Behavior >> addSelector: aSymbol withMethod: aCompiledMethod [
	"Install aCompiledMethod under aSymbol (§28.3; Behavior >> primAddSelector:withMethod:):
	rejected with InvalidArgument unless the receiver is the class aCompiledMethod was compiled
	for or a subclass of it (D141), with ProtectedSemanticsError when aSymbol is a protected
	semantic operation of a value class and with TransactionEffectError inside a transaction,
	before any effect and any announcement. Once
	installed, the change is announced to SystemChangeNotifier (ADR-014 §5, ADR-017 J) as
	#methodAdded, or #methodChanged when the selector had a method; since slice WS-MC1a the record
	names the method installed (ADR-035 J.9), so that a reader takes its source from the record."
	| kind |
	kind := (self includesSelector: aSymbol) ifTrue: [ #methodChanged ] ifFalse: [ #methodAdded ].
	self primAddSelector: aSymbol withMethod: aCompiledMethod.
	SystemChangeNotifier notify: (SystemChange kind: kind behavior: self selector: aSymbol method: aCompiledMethod)
]

{ #category : #'*System' }
Behavior >> removeSelector: aSymbol [
	"Remove the method installed under aSymbol (§28.3; Behavior >> primRemoveSelector:),
	KeyNotFound when there is none; once removed, the change is announced to
	SystemChangeNotifier as #methodRemoved (ADR-017 J)."
	self primRemoveSelector: aSymbol.
	SystemChangeNotifier notify: (SystemChange kind: #methodRemoved behavior: self selector: aSymbol)
]
