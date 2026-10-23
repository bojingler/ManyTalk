"I read a Tonel class header into a ClassDefinition value (ADR-021 B.1, B.6; ADR-004), the
mirror of mt_syntax::tonel's header reader: an optional leading comment (a Smalltalk comment in
double quotes, "" standing for one quote), then Class { ... } or Extension { ... } written as a STON
dictionary — dictionaries { key : value, ... }, arrays [ value, ... ], symbols #name, #name:with:
and #'quoted', strings '...' with '' escapes, integers, nil, true and false; keys are symbols or
strings. I read headers, never whole files: the text after the header dictionary must be empty but
for whitespace and comments (B.6: the image reaches no file; parcels bring the file reader in M10),
so what I read is the header the browser shows (ToolSession definitionOf:) or sends back for a
class definition (code.defineClass, C.3–C.5).

The Class keys, as the Rust reader takes them: #name and #superclass (required; nil for the root),
#category, #kind (#identity by default, #value or #abstract), #type (#normal, #variable, #bytes or
#variableByte, #words or #variableWord, #weak, #immediate, #ephemeron, #compiledMethod; normalised to
the corpus's spelling), #instVars, #classVars and #classInstVars (an entry a name, or a form marker
and a name — 'var Armed' today, 'local Cache := [ Dictionary new ]' with slice WS-B7.1's forms, read
as VariableDeclarations), #fields, #equalityKey (every field by default), #constraints, #domain
(value classes), #escapeSchema (an EscapeSchemaDefinition), #exportProjection (an
ExportProjectionDefinition) and #comment; every other key is kept as data in extra. The structural
rules of §1.7.1 are checked here as the Rust reader checks them — distinct names, keys and
constraints naming declared fields, identity classes without value keys, value classes without
#instVars or a reference shape —; every error is a ParseError with the Rust reader's message and
the line and column of the header dictionary (or of the malformed text). The declaration primitives
(classDefine, C.3) validate the semantics afterwards.

A read is a pure computation over the text (ADR-009 P8); I hold the bytes of one read and nothing
else."
Class {
	#name : #ClassDefinitionReader,
	#superclass : #IdentityObject,
	#instVars : [ 'source', 'bytes', 'size', 'position', 'headerStart' ],
	#category : 'Kernel-Compiler'
}

{ #category : #reading }
ClassDefinitionReader class >> read: aString [
	"The ClassDefinition of the Class or Extension header aString, or a ParseError."
	^ self new readHeader: aString
]

{ #category : #constants }
ClassDefinitionReader class >> classKeys [
	"The header keys the reader interprets (tonel::CLASS_KEYS)."
	^ #(#name #superclass #category #kind #type #instVars #classVars #classInstVars #fields #equalityKey #constraints #domain #escapeSchema #exportProjection #comment)
]

{ #category : #constants }
ClassDefinitionReader class >> schemaKeys [
	^ #(#tag #delivery #fields #omitting #causalLimit)
]

{ #category : #constants }
ClassDefinitionReader class >> projectionKeys [
	^ #(#fields #limits)
]

{ #category : #constants }
ClassDefinitionReader class >> instanceShapes [
	"The #type words with the corpus's spelling they normalise to."
	^ #( #(normal normal) #(variable variable) #(bytes variableByte) #(variableByte variableByte) #(words variableWord) #(variableWord variableWord) #(weak weak) #(immediate immediate) #(ephemeron ephemeron) #(compiledMethod compiledMethod) )
]

{ #category : #reading }
ClassDefinitionReader >> readHeader: aString [
	"The whole read: the comment, the keyword, the dictionary, the checks, and nothing after."
	| leadingComment keywordStart keyword pairs definition |
	source := aString.
	bytes := aString asByteArray.
	size := bytes size.
	position := 0.
	self skipWhitespace.
	leadingComment := (self byteAt: position) = 34 ifTrue: [ self commentString ] ifFalse: [ nil ].
	self skipWhitespace.
	keywordStart := position.
	keyword := self identifier: '''Class'' or ''Extension'''.
	self skipWhitespace.
	headerStart := position.
	pairs := self headerPairs.
	definition := keyword = 'Class'
		ifTrue: [ self classDefinitionFrom: pairs comment: leadingComment ]
		ifFalse: [
			keyword = 'Extension'
				ifTrue: [ self extensionDefinitionFrom: pairs ]
				ifFalse: [ self errorAt: keywordStart problem: '''Class'' or ''Extension'' expected, found "' , keyword , '"' ] ].
	self skipWhitespaceAndComments.
	position < size ifTrue: [
		^ self errorAt: position problem: 'unexpected text after the class header (ClassDefinitionReader reads headers, not files: ADR-021 B.6)' ].
	^ definition
]

{ #category : #errors }
ClassDefinitionReader >> errorAt: anOffset problem: aString [
	^ (ParseError problem: aString start: anOffset end: anOffset in: source) signal
]

{ #category : #errors }
ClassDefinitionReader >> headerError: aString [
	"An error about the header dictionary, pointing at its opening brace (Header::error)."
	^ self errorAt: headerStart problem: aString
]

{ #category : #errors }
ClassDefinitionReader >> found [
	"What is at the current position, for messages: end of file, or the next word in double
	quotes (Scanner::found)."
	| var scan var count |
	position >= size ifTrue: [ ^ 'end of file' ].
	scan := position.
	count := 0.
	[ scan < size and: [ count < 20 and: [ (Scanner isSeparatorByte: (bytes at: scan + 1)) not ] ] ] whileTrue: [
		scan := scan + (Scanner utf8LengthAt: scan inBytes: bytes).
		count := count + 1 ].
	scan = position ifTrue: [ scan := position + (Scanner utf8LengthAt: position inBytes: bytes) ].
	^ '"' , (bytes decodeUtf8From: position + 1 to: scan) , '"'
]

{ #category : #scanning }
ClassDefinitionReader >> byteAt: anOffset [
	^ anOffset < size ifTrue: [ bytes at: anOffset + 1 ] ifFalse: [ -1 ]
]

{ #category : #scanning }
ClassDefinitionReader >> skipWhitespace [
	[ position < size and: [ Scanner isSeparatorByte: (bytes at: position + 1) ] ] whileTrue: [ position := position + 1 ]
]

{ #category : #scanning }
ClassDefinitionReader >> skipWhitespaceAndComments [
	"Whitespace and ordinary comments (no escapes, as in method bodies)."
	[ self skipWhitespace.
	  (self byteAt: position) = 34 ] whileTrue: [
		| close |
		close := self indexOfByte: 34 from: position + 1.
		close < 0 ifTrue: [ ^ self errorAt: position problem: 'unterminated comment' ].
		position := close + 1 ]
]

{ #category : #scanning }
ClassDefinitionReader >> indexOfByte: aByte from: anOffset [
	| var index |
	index := anOffset.
	[ index < size ] whileTrue: [
		(bytes at: index + 1) = aByte ifTrue: [ ^ index ].
		index := index + 1 ].
	^ -1
]

{ #category : #scanning }
ClassDefinitionReader >> commentString [
	"A Tonel comment at the current position: the text between the quotes, "" one quote."
	| commentStart builder var segmentStart |
	commentStart := position.
	position := position + 1.
	builder := StringBuilder new.
	segmentStart := position.
	[ true ] whileTrue: [
		| byte |
		position >= size ifTrue: [ ^ self errorAt: commentStart problem: 'unterminated comment' ].
		byte := bytes at: position + 1.
		byte = 34
			ifTrue: [
				builder nextPutAll: (bytes decodeUtf8From: segmentStart + 1 to: position).
				(self byteAt: position + 1) = 34
					ifTrue: [
						builder nextPut: $".
						position := position + 2.
						segmentStart := position ]
					ifFalse: [
						position := position + 1.
						^ builder contents ] ]
			ifFalse: [ position := position + 1 ] ]
]

{ #category : #scanning }
ClassDefinitionReader >> quotedString [
	"A '...' string at the current position, '' one quote."
	| stringStart builder var segmentStart |
	stringStart := position.
	position := position + 1.
	builder := StringBuilder new.
	segmentStart := position.
	[ true ] whileTrue: [
		| byte |
		position >= size ifTrue: [ ^ self errorAt: stringStart problem: 'unterminated string' ].
		byte := bytes at: position + 1.
		byte = 39
			ifTrue: [
				builder nextPutAll: (bytes decodeUtf8From: segmentStart + 1 to: position).
				(self byteAt: position + 1) = 39
					ifTrue: [
						builder nextPut: $'.
						position := position + 2.
						segmentStart := position ]
					ifFalse: [
						position := position + 1.
						^ builder contents ] ]
			ifFalse: [ position := position + 1 ] ]
]

{ #category : #scanning }
ClassDefinitionReader >> isNameByte: aByte [
	^ (aByte between: 97 and: 122) or: [ (aByte between: 65 and: 90) or: [ (aByte between: 48 and: 57) or: [ aByte = 95 ] ] ]
]

{ #category : #scanning }
ClassDefinitionReader >> identifier: what [
	"An ASCII identifier at the current position, or the error naming what was expected."
	| identifierStart first |
	identifierStart := position.
	first := self byteAt: position.
	((first between: 97 and: 122) or: [ (first between: 65 and: 90) or: [ first = 95 ] ])
		ifFalse: [ ^ self errorAt: position problem: what , ' expected, found ' , self found ].
	[ self isNameByte: (self byteAt: position) ] whileTrue: [ position := position + 1 ].
	^ bytes decodeUtf8From: identifierStart + 1 to: position
]

{ #category : #scanning }
ClassDefinitionReader >> expect: aByte what: aString [
	(self byteAt: position) = aByte
		ifTrue: [ position := position + 1 ]
		ifFalse: [ self errorAt: position problem: aString , ' expected, found ' , self found ]
]

{ #category : #ston }
ClassDefinitionReader >> stonValue [
	"A STON value at the current position, in the reader's own form: nil, true, false, an
	Integer, a String, a Symbol, { #array. items } or { #dictionary. pairs } (pairs an
	OrderedCollection of key -> value Associations with Symbol keys)."
	| valueStart byte |
	self skipWhitespace.
	valueStart := position.
	position >= size ifTrue: [ ^ self errorAt: position problem: 'STON value expected, found end of file' ].
	byte := bytes at: position + 1.
	byte = 35 ifTrue: [ ^ self stonSymbol ].
	byte = 39 ifTrue: [ ^ self quotedString ].
	byte = 91 ifTrue: [ ^ self stonArray ].
	byte = 123 ifTrue: [ ^ self stonDictionary ].
	(byte = 45 or: [ byte between: 48 and: 57 ]) ifTrue: [ ^ self stonInteger ].
	((byte between: 97 and: 122) or: [ byte between: 65 and: 90 ]) ifTrue: [
		| word |
		word := self identifier: 'STON value'.
		word = 'nil' ifTrue: [ ^ nil ].
		word = 'true' ifTrue: [ ^ true ].
		word = 'false' ifTrue: [ ^ false ].
		^ self errorAt: valueStart problem: 'STON value expected, found the word "' , word , '" (symbols are written #' , word , ')' ].
	^ self errorAt: valueStart problem: 'STON value expected, found ' , self found
]

{ #category : #ston }
ClassDefinitionReader >> stonSymbol [
	| symbolStart nameStart |
	symbolStart := position.
	position := position + 1.
	(self byteAt: position) = 39 ifTrue: [ ^ self quotedString asSymbol ].
	nameStart := position.
	[ (self isNameByte: (self byteAt: position)) or: [ (self byteAt: position) = 58 ] ] whileTrue: [ position := position + 1 ].
	position = nameStart ifTrue: [ ^ self errorAt: symbolStart problem: 'symbol name expected after ''#''' ].
	^ (bytes decodeUtf8From: nameStart + 1 to: position) asSymbol
]

{ #category : #ston }
ClassDefinitionReader >> stonInteger [
	"An optionally negative decimal integer within the i64 range (Rust's STON integers)."
	| integerStart var scan text value |
	integerStart := position.
	scan := position + 1.
	[ (self byteAt: scan) between: 48 and: 57 ] whileTrue: [ scan := scan + 1 ].
	text := bytes decodeUtf8From: integerStart + 1 to: scan.
	value := text asInteger.
	(value isNil or: [ value > 9223372036854775807 or: [ value < -9223372036854775808 ] ]) ifTrue: [
		^ self errorAt: integerStart problem: 'invalid STON integer "' , text , '"' ].
	position := scan.
	^ value
]

{ #category : #ston }
ClassDefinitionReader >> stonArray [
	"[ value, ... ] as { #array. items }."
	| items |
	self skipWhitespace.
	self expect: 91 what: '''[''' .
	items := OrderedCollection new.
	[ true ] whileTrue: [
		self skipWhitespace.
		(self byteAt: position) = 93 ifTrue: [
			position := position + 1.
			^ Array with: #array with: items ].
		items isEmpty ifFalse: [
			self expect: 44 what: ''','' or '']'' in STON array'.
			self skipWhitespace ].
		items add: self stonValue ]
]

{ #category : #ston }
ClassDefinitionReader >> stonDictionary [
	"{ key : value, ... } as { #dictionary. pairs }."
	^ Array with: #dictionary with: self dictionaryPairs
]

{ #category : #ston }
ClassDefinitionReader >> dictionaryPairs [
	"The key -> value pairs of a dictionary at the current position, an OrderedCollection."
	| pairs |
	self skipWhitespace.
	self expect: 123 what: '''{'''.
	pairs := OrderedCollection new.
	[ true ] whileTrue: [
		| keyStart key value |
		self skipWhitespace.
		(self byteAt: position) = 125 ifTrue: [
			position := position + 1.
			^ pairs ].
		pairs isEmpty ifFalse: [
			self expect: 44 what: ''','' or ''}'' in STON dictionary'.
			self skipWhitespace ].
		keyStart := position.
		key := self stonValue.
		(key isSymbol or: [ key isString ]) ifFalse: [ ^ self errorAt: keyStart problem: 'dictionary keys must be symbols or strings' ].
		self skipWhitespace.
		self expect: 58 what: ''':'' after dictionary key'.
		self skipWhitespace.
		value := self stonValue.
		pairs add: key asSymbol -> value ]
]

{ #category : #ston }
ClassDefinitionReader >> headerPairs [
	"The header dictionary's pairs, each key given once."
	| pairs seen |
	pairs := self dictionaryPairs.
	seen := Set new.
	pairs do: [ :each |
		(seen includes: each key) ifTrue: [ ^ self headerError: 'header key #' , each key asString , ' is given twice' ].
		seen add: each key ].
	^ pairs
]

{ #category : #ston }
ClassDefinitionReader >> describe: aDatum [
	"nil, a boolean, an integer, a string, a symbol, an array or a dictionary (StonValue::describe)."
	aDatum isNil ifTrue: [ ^ 'nil' ].
	(aDatum == true or: [ aDatum == false ]) ifTrue: [ ^ 'a boolean' ].
	aDatum isInteger ifTrue: [ ^ 'an integer' ].
	aDatum isSymbol ifTrue: [ ^ 'a symbol' ].
	aDatum isString ifTrue: [ ^ 'a string' ].
	^ (aDatum at: 1) == #array ifTrue: [ 'an array' ] ifFalse: [ 'a dictionary' ]
]

{ #category : #ston }
ClassDefinitionReader >> isDictionary: aDatum [
	^ aDatum isArray and: [ aDatum size = 2 and: [ (aDatum at: 1) == #dictionary ] ]
]

{ #category : #ston }
ClassDefinitionReader >> isStonArray: aDatum [
	^ aDatum isArray and: [ aDatum size = 2 and: [ (aDatum at: 1) == #array ] ]
]

{ #category : #ston }
ClassDefinitionReader >> nameOf: aDatum [
	"The text of a symbol or string datum as a Symbol, or nil."
	^ (aDatum isSymbol or: [ aDatum isString ]) ifTrue: [ aDatum asSymbol ] ifFalse: [ nil ]
]

{ #category : #ston }
ClassDefinitionReader >> datumOf: aDatum [
	"The reader's form of a STON value as the public datum of a ClassDefinition: arrays become
	read-only Arrays, dictionaries read-only Arrays of key -> datum Associations."
	(self isStonArray: aDatum) ifTrue: [ ^ ((aDatum at: 2) collect: [ :each | self datumOf: each ]) asArray asReadOnlyCopy ].
	(self isDictionary: aDatum) ifTrue: [ ^ ((aDatum at: 2) collect: [ :each | each key -> (self datumOf: each value) ]) asArray asReadOnlyCopy ].
	^ aDatum
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs has: aKey [
	^ pairs anySatisfy: [ :each | each key == aKey ]
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs at: aKey [
	"The datum of a key, nil when absent."
	| pair |
	pair := pairs detect: [ :each | each key == aKey ] ifNone: [ nil ].
	^ pair isNil ifTrue: [ nil ] ifFalse: [ pair value ]
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs requiredName: aKey [
	| datum name |
	(self pairs: pairs has: aKey) ifFalse: [ ^ self headerError: 'missing header key #' , aKey asString ].
	datum := self pairs: pairs at: aKey.
	name := self nameOf: datum.
	(name isNil or: [ name isEmpty ]) ifTrue: [
		^ self headerError: '#' , aKey asString , ' must be a symbol or string, found ' , (self describe: datum) ].
	^ name
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs optionalName: aKey [
	"The Symbol of a symbol or string value, nil when the key is absent or nil."
	| datum name |
	datum := self pairs: pairs at: aKey.
	datum isNil ifTrue: [ ^ nil ].
	name := self nameOf: datum.
	name isNil ifTrue: [ ^ self headerError: '#' , aKey asString , ' must be a symbol or string, found ' , (self describe: datum) ].
	^ name
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs optionalText: aKey [
	"The String of a symbol or string value, nil when the key is absent or nil."
	| name |
	name := self pairs: pairs optionalName: aKey.
	^ name isNil ifTrue: [ nil ] ifFalse: [ name asString ]
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs optionalInteger: aKey [
	| datum |
	datum := self pairs: pairs at: aKey.
	datum isNil ifTrue: [ ^ nil ].
	datum isInteger ifFalse: [ ^ self headerError: '#' , aKey asString , ' must be an integer, found ' , (self describe: datum) ].
	^ datum
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs nameList: aKey [
	"An array of symbols or strings as an Array of Symbols, empty when absent or nil."
	| datum |
	datum := self pairs: pairs at: aKey.
	datum isNil ifTrue: [ ^ #() ].
	(self isStonArray: datum) ifFalse: [ ^ self headerError: '#' , aKey asString , ' must be an array of names, found ' , (self describe: datum) ].
	^ (datum at: 2) asArray collect: [ :each |
		| name |
		name := self nameOf: each.
		(name isNil or: [ name isEmpty ]) ifTrue: [
			self headerError: '#' , aKey asString , ' must contain symbols or strings, found ' , (self describe: each) ].
		name ]
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs pairList: aKey [
	"A dictionary value as an Array of key -> datum Associations (the datum in the reader's
	form), empty when absent or nil."
	| datum |
	datum := self pairs: pairs at: aKey.
	datum isNil ifTrue: [ ^ #() ].
	(self isDictionary: datum) ifFalse: [ ^ self headerError: '#' , aKey asString , ' must be a dictionary, found ' , (self describe: datum) ].
	^ (datum at: 2) asArray
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs namePairs: aKey [
	"A dictionary whose values are all names, as key -> Symbol Associations."
	^ (self pairs: pairs pairList: aKey) collect: [ :each |
		| name |
		name := self nameOf: each value.
		name isNil ifTrue: [
			self headerError: '#' , aKey asString , ' values must be symbols, found ' , (self describe: each value) , ' for #' , each key asString ].
		each key -> name ]
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs unknownKeysBut: knownKeys [
	"The uninterpreted keys as key -> datum Associations, in header order."
	^ (pairs reject: [ :each | knownKeys includes: each key ]) asArray collect: [ :each | each key -> (self datumOf: each value) ]
]

{ #category : #'header keys' }
ClassDefinitionReader >> checkDistinct: names in: aKey [
	| seen |
	seen := Set new.
	names do: [ :each |
		(seen includes: each) ifTrue: [ ^ self headerError: '#' , aKey asString , ' names #' , each asString , ' twice' ].
		seen add: each ]
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs declarations: aKey [
	"The class-side declarations of #classVars or #classInstVars as VariableDeclarations
	(ADR-014 §2, ADR-021 F.1): an entry is a name, or a form marker and a name, optionally
	followed by := and the initialisation rule's text for the local, dynamic and once forms."
	| datum |
	datum := self pairs: pairs at: aKey.
	datum isNil ifTrue: [ ^ #() ].
	(self isStonArray: datum) ifFalse: [ ^ self headerError: '#' , aKey asString , ' must be an array of names, found ' , (self describe: datum) ].
	^ (datum at: 2) asArray collect: [ :each |
		| text |
		text := self nameOf: each.
		text isNil ifTrue: [
			self headerError: '#' , aKey asString , ' must contain symbols or strings, found ' , (self describe: each) ].
		self declarationOf: text asString in: aKey ]
]

{ #category : #'header keys' }
ClassDefinitionReader >> declarationOf: aString in: aKey [
	"One entry's VariableDeclaration, or the error naming the entry."
	| assignIndex declaration rule words form name valid |
	assignIndex := aString indexOfSubstring: ':='.
	declaration := assignIndex = 0 ifTrue: [ aString ] ifFalse: [ aString copyFrom: 1 to: assignIndex - 1 ].
	rule := assignIndex = 0 ifTrue: [ nil ] ifFalse: [ (aString copyFrom: assignIndex + 2 to: aString size) trimmed ].
	words := declaration substrings.
	form := words size = 1
		ifTrue: [ #constant ]
		ifFalse: [ words size = 2 ifTrue: [ words first asSymbol ] ifFalse: [ nil ] ].
	name := words size = 1
		ifTrue: [ words first ]
		ifFalse: [ words size = 2 ifTrue: [ words at: 2 ] ifFalse: [ nil ] ].
	valid := name notNil
		and: [ (self isVariableName: name)
		and: [ form == #constant or: [ VariableDeclaration markers includes: form ] ] ].
	valid ifFalse: [
		^ self headerError: '#' , aKey asString , ' entry ' , aString printString , ' must be a variable name, or a form marker (var, local, dynamic, once) and a variable name (ADR-014 §2, ADR-021 F.1)' ].
	(rule notNil and: [ (VariableDeclaration formsWithRules includes: form) not ]) ifTrue: [
		^ self headerError: '#' , aKey asString , ' entry ' , aString printString , ' declares an initialisation rule; only local, dynamic and once take one (ADR-021 F.1)' ].
	(rule notNil and: [ rule isEmpty ]) ifTrue: [
		^ self headerError: '#' , aKey asString , ' entry ' , aString printString , ' has an empty initialisation rule after :=' ].
	^ VariableDeclaration name: name asSymbol form: form rule: rule
]

{ #category : #'header keys' }
ClassDefinitionReader >> isVariableName: aString [
	"An identifier of the lexer that is not a reserved word (tonel::is_variable_name)."
	| nameBytes |
	aString isEmpty ifTrue: [ ^ false ].
	nameBytes := aString asByteArray.
	((Scanner isLetterAt: 0 inBytes: nameBytes) or: [ (nameBytes at: 1) = 95 ]) ifFalse: [ ^ false ].
	(aString allSatisfy: [ :each | (Scanner isLetterCodePoint: each codePoint) or: [ each isDigit or: [ each = $_ ] ] ]) ifFalse: [ ^ false ].
	^ (Scanner isReservedWord: aString) not
]

{ #category : #definitions }
ClassDefinitionReader >> extensionDefinitionFrom: pairs [
	| name |
	name := self pairs: pairs requiredName: #name.
	pairs do: [ :each | each key == #name ifFalse: [ ^ self headerError: 'unknown header key #' , each key asString ] ].
	^ ClassDefinition extensionNamed: name
]

{ #category : #definitions }
ClassDefinitionReader >> classDefinitionFrom: pairs comment: leadingComment [
	"The checks of tonel::class_header, in its order, then the value."
	| name superclassName kind type instanceVariables classVariables classInstanceVariables fields constraints domain equalityKey |
	name := self pairs: pairs requiredName: #name.
	(self pairs: pairs has: #superclass) ifFalse: [ ^ self headerError: 'missing header key #superclass (write nil for the root)' ].
	superclassName := self pairs: pairs optionalName: #superclass.
	kind := self kindFrom: pairs.
	type := self typeFrom: pairs.
	instanceVariables := self pairs: pairs nameList: #instVars.
	instanceVariables do: [ :each |
		(each asString anySatisfy: [ :character | character isSeparator ]) ifTrue: [
			^ self headerError: '#instVars entry ' , each asString printString , ' is not a variable name (an instance variable is always mutable; `var` marks temporaries and class-side variables, ADR-012, ADR-014)' ] ].
	classVariables := self pairs: pairs declarations: #classVars.
	classInstanceVariables := self pairs: pairs declarations: #classInstVars.
	fields := self pairs: pairs nameList: #fields.
	constraints := self pairs: pairs namePairs: #constraints.
	domain := self pairs: pairs optionalName: #domain.
	equalityKey := (self pairs: pairs has: #equalityKey)
		ifTrue: [ self pairs: pairs nameList: #equalityKey ]
		ifFalse: [ fields ].
	kind == #identity
		ifTrue: [
			#(#fields #equalityKey #constraints #domain) do: [ :each |
				(self pairs: pairs has: each) ifTrue: [
					^ self headerError: '#' , each asString , ' is only allowed with #kind : #value or #abstract' ] ].
			self checkDistinct: instanceVariables in: #instVars ]
		ifFalse: [
			(self pairs: pairs has: #instVars) ifTrue: [ ^ self headerError: 'a value class declares #fields, not #instVars' ].
			(type == #weak or: [ type == #ephemeron or: [ type == #compiledMethod ] ]) ifTrue: [
				^ self headerError: 'a value class cannot have the #type ' , (self pairs: pairs optionalName: #type) asString ].
			self checkDistinct: fields in: #fields.
			self checkDistinct: equalityKey in: #equalityKey.
			equalityKey do: [ :each |
				(fields includes: each) ifFalse: [ ^ self headerError: '#equalityKey entry #' , each asString , ' is not a declared field' ] ].
			constraints do: [ :each |
				(fields includes: each key) ifFalse: [ ^ self headerError: '#constraints entry #' , each key asString , ' is not a declared field' ] ] ].
	self checkDistinct: (classVariables collect: [ :each | each name ]) in: #classVars.
	self checkDistinct: (classInstanceVariables collect: [ :each | each name ]) in: #classInstVars.
	^ ClassDefinition
		name: name
		superclassName: superclassName
		kind: kind
		type: type
		instanceVariables: instanceVariables
		classVariables: classVariables
		classInstanceVariables: classInstanceVariables
		category: (self pairs: pairs optionalText: #category)
		comment: (self commentFrom: pairs leading: leadingComment)
		fields: fields
		equalityKey: equalityKey
		constraints: constraints
		domain: domain
		escapeSchema: (self escapeSchemaFrom: pairs)
		exportProjection: (self exportProjectionFrom: pairs)
		extra: (self pairs: pairs unknownKeysBut: self class classKeys)
]

{ #category : #definitions }
ClassDefinitionReader >> kindFrom: pairs [
	| word |
	word := self pairs: pairs optionalName: #kind.
	(word isNil or: [ word == #identity ]) ifTrue: [ ^ #identity ].
	(word == #value or: [ word == #abstract ]) ifTrue: [ ^ word ].
	^ self headerError: '#kind must be #identity, #value or #abstract, found #' , word asString
]

{ #category : #definitions }
ClassDefinitionReader >> typeFrom: pairs [
	| word shape |
	word := self pairs: pairs optionalName: #type.
	word isNil ifTrue: [ ^ #normal ].
	shape := self class instanceShapes detect: [ :each | (each at: 1) == word ] ifNone: [ nil ].
	shape isNil ifTrue: [ ^ self headerError: 'unknown instance #type #' , word asString ].
	^ shape at: 2
]

{ #category : #definitions }
ClassDefinitionReader >> commentFrom: pairs leading: leadingComment [
	| headerComment |
	headerComment := self pairs: pairs optionalText: #comment.
	(leadingComment notNil and: [ headerComment notNil ]) ifTrue: [
		^ self headerError: 'the comment is given both before the header and as #comment' ].
	^ leadingComment isNil ifTrue: [ headerComment ] ifFalse: [ leadingComment ]
]

{ #category : #definitions }
ClassDefinitionReader >> escapeSchemaFrom: pairs [
	"The #escapeSchema value as an EscapeSchemaDefinition, or nil (tonel::escape_schema)."
	| datum schemaPairs causalLimit |
	datum := self pairs: pairs at: #escapeSchema.
	datum isNil ifTrue: [ ^ nil ].
	(self isDictionary: datum) ifFalse: [ ^ self headerError: '#escapeSchema must be a dictionary' ].
	schemaPairs := datum at: 2.
	causalLimit := self pairs: schemaPairs optionalInteger: #causalLimit.
	(causalLimit notNil and: [ causalLimit < 0 ]) ifTrue: [
		^ self headerError: '#causalLimit must be a non-negative integer, found ' , causalLimit printString ].
	^ EscapeSchemaDefinition
		tag: (self pairs: schemaPairs requiredName: #tag)
		delivery: (self pairs: schemaPairs optionalName: #delivery)
		fields: (self pairs: schemaPairs namePairs: #fields)
		omitting: ((self pairs: schemaPairs pairList: #omitting) collect: [ :each | each key -> (self datumOf: each value) ])
		causalLimit: causalLimit
		extra: (self pairs: schemaPairs unknownKeysBut: self class schemaKeys)
]

{ #category : #definitions }
ClassDefinitionReader >> exportProjectionFrom: pairs [
	"The #exportProjection value as an ExportProjectionDefinition, or nil
	(tonel::export_projection)."
	| datum projectionPairs limits |
	datum := self pairs: pairs at: #exportProjection.
	datum isNil ifTrue: [ ^ nil ].
	(self isDictionary: datum) ifFalse: [ ^ self headerError: '#exportProjection must be a dictionary' ].
	projectionPairs := datum at: 2.
	(self pairs: projectionPairs has: #fields) ifFalse: [ ^ self headerError: 'missing #fields in #exportProjection' ].
	limits := (self pairs: projectionPairs pairList: #limits) collect: [ :each |
		each value isInteger ifFalse: [
			self headerError: '#limits values must be integers, found ' , (self describe: each value) , ' for #' , each key asString ].
		each key -> each value ].
	^ ExportProjectionDefinition
		fields: (self pairs: projectionPairs namePairs: #fields)
		limits: limits
		extra: (self pairs: projectionPairs unknownKeysBut: self class projectionKeys)
]
