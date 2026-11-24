"I am the workspace façade of the declarative value mechanism (spec §1.7.1):

	ValueClass named: #Point fields: #(x y) equalityKey: #(x y)

answers a new concrete value class whose descriptor the runtime has validated and established
(ADR-004). The normal way to declare a value class is the class header of a Tonel file
(#kind : #value, #fields, #equalityKey, #constraints); both forms reach the same privileged
primitive, which is not an ordinary message protocol capable of redefining value semantics. The
new class is answered, not bound: binding its name in Smalltalk is a separate synchronised
binding modification (§1.10). Its class side is sealed when the definition completes (ADR-014
§1): it declares no class-side variables and has no class-side initialize. Every declaration
receives a fresh nominal equality domain, even when a class of the same name existed before
(§1.7.2). I have no instances. My primitive methods are privateNamed:fields:equalityKey:constraints:
and its exportProjection: form, which announce nothing; the public named:fields:equalityKey:constraints:
and named:fields:equalityKey:constraints:exportProjection: and, since slice WS-MV1 (ADR-035 K.2,
J.9), the primitives' own selectors primNamed:fields:equalityKey:constraints: and its
exportProjection: form are System's extensions, which announce every new class to
SystemChangeNotifier (ADR-017 J)."
Class {
	#name : #ValueClass,
	#superclass : #IdentityObject,
	#category : 'Kernel-Values'
}

{ #category : #'instance creation' }
ValueClass class >> new [
	^ self shouldNotImplement
]

{ #category : #declaring }
ValueClass class >> named: aSymbol fields: fieldSymbols equalityKey: keySymbols [
	^ self named: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: nil
]

{ #category : #declaring }
ValueClass class >> named: aSymbol fields: fieldSymbols [
	^ self named: aSymbol fields: fieldSymbols equalityKey: fieldSymbols constraints: nil
]

{ #category : #declaring }
ValueClass class >> privateNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil [
	"Validate and establish a complete value descriptor and a fresh concrete subclass of
	ValueObject (§1.7.1, §1.9.2): the declaration primitive, without the announcement. Fields
	must be distinct Symbols, key entries must name declared fields without repetition, and
	every constraint must belong to the supported vocabulary; otherwise InvalidDeclaration is
	signalled and no class exists. Forbidden inside a transaction (code modification, §28.3).
	The announcing primNamed:fields:equalityKey:constraints: and named:fields:equalityKey:constraints:
	(System) call me and then announce the new class to SystemChangeNotifier (ADR-017 J; slice
	WS-MV1). Sent from elsewhere outside the build's load step, I announce as primNamed:… does
	(the review's M1)."
	<primitive: #valueClassDeclare>
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self primNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil ].
	^ InvalidDeclaration signal: 'invalid value declaration for ', aSymbol printString
]

{ #category : #declaring }
ValueClass class >> privateNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil exportProjection: aProjectionOrNil [
	"As privateNamed:fields:equalityKey:constraints:, establishing the class's export projection
	with it (ADR-016 §3), the run-time form of the header's #exportProjection:. The projection is
	validated completely before anything is created — every field one of the class's fields
	named once, every kind supported, every limit known, named once and in range, no other key
	— otherwise InvalidDeclaration is signalled and no class exists. The announcing selectors are
	System's primNamed:fields:equalityKey:constraints:exportProjection: and
	named:fields:equalityKey:constraints:exportProjection:; sent from elsewhere outside the load
	step, I announce as they do (the review's M1)."
	<primitive: #valueClassDeclare>
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self primNamed: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil exportProjection: aProjectionOrNil ].
	^ InvalidDeclaration signal: 'invalid value declaration for ', aSymbol printString
]
