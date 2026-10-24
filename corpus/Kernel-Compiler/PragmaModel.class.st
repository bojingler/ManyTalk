"I am a pragma other than the primitive declaration, kept as data on a MethodModel (ADR-021 B.1),
the mirror of mt_bytecode::model::PragmaDecl: the selector (a Symbol) and the literal arguments as
values — Integers, Floats, Characters, Strings, Symbols, ByteArrays, true, false, nil and read-only
Arrays of those for literal arrays — in a read-only Array. The assembly (B.2) writes the method's
PRAGMAS slot from these; CompiledMethod >> pragmas answers them back as selector -> arguments
Associations (#conforms: -> #('F-34.3-047')). printOn: prints the pragma as the disassembler does:
<conforms: 'F-1'>, <flag>, <+ 1>."
Class {
	#name : #PragmaModel,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #selector, #arguments ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
PragmaModel class >> selector: aSymbol arguments: aCollection [
	"The pragma aSymbol with its literal arguments (any collection, copied read-only)."
	^ self basicNew setSelector: aSymbol arguments: aCollection asArray asReadOnlyCopy; complete
]

{ #category : #initialization }
PragmaModel >> setSelector: aSymbol arguments: anArray [
	selector := aSymbol.
	arguments := anArray
]

{ #category : #accessing }
PragmaModel >> selector [
	^ selector
]

{ #category : #accessing }
PragmaModel >> arguments [
	"The literal arguments, a read-only Array of values."
	^ arguments
]

{ #category : #printing }
PragmaModel >> printOn: aStream [
	"<selector> alone, keyword parts each with their argument, or a binary selector with its
	arguments (disassembler::write_pragma)."
	| parts |
	aStream nextPut: $<.
	arguments isEmpty ifTrue: [ ^ aStream nextPutAll: selector asString; nextPut: $> ].
	parts := self keywordParts.
	(parts size = arguments size and: [ selector asString last = $: ])
		ifTrue: [
			parts doWithIndex: [ :part :index |
				index > 1 ifTrue: [ aStream space ].
				aStream nextPutAll: part; space.
				MethodModel printLiteral: (arguments at: index) on: aStream ] ]
		ifFalse: [
			aStream nextPutAll: selector asString.
			arguments do: [ :each | aStream space. MethodModel printLiteral: each on: aStream ] ].
	aStream nextPut: $>
]

{ #category : #printing }
PragmaModel >> keywordParts [
	"The selector split after every colon (at:put: -> at: put:), an Array of Strings."
	^ self class keywordPartsOf: selector
]

{ #category : #printing }
PragmaModel class >> keywordPartsOf: aSelector [
	"A selector (a Symbol or String) split after every colon, as Rust's split_inclusive(':')
	splits it: at:put: -> #('at:' 'put:'), foo -> #('foo'), + -> #('+')."
	| parts builder |
	parts := OrderedCollection new.
	builder := StringBuilder new.
	aSelector asString do: [ :each |
		builder nextPut: each.
		each = $: ifTrue: [ parts add: builder contents. builder reset ] ].
	builder size > 0 ifTrue: [ parts add: builder contents ].
	^ parts asArray
]
