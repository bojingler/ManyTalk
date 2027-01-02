"I read a Tonel class header into a ClassDefinition value (ADR-021 B.1, B.6; ADR-004), the
mirror of mt_syntax::tonel's header reader: an optional leading comment (a Smalltalk comment in
double quotes, "" standing for one quote), then Class { ... } or Extension { ... } written as a STON
dictionary — dictionaries { key : value, ... }, arrays [ value, ... ], symbols #name, #name:with:
and #'quoted', strings '...' with '' escapes, integers, nil, true and false; keys are symbols or
strings. I read headers, never whole files: the text after the header dictionary must be empty but
for whitespace and comments (B.6: the image reaches no file; parcels bring the file reader in M10),
so what I read is the header the browser shows (ToolSession definitionOf:) or sends back for a
class definition (code.defineClass, C.3–C.5). Since slice WS-K45 I also read a package.st's text,
which is a header alone (readPackage:, tonel::parse_package's checks and messages), for the sources
writer's poll and the tools' Load from disk… and adopt_changes, which take a changed package.st in.

The Class keys, as the Rust reader takes them: #name and #superclass (required; nil for the root;
never WeakArray or Ephemeron, which take no subclass in M8, ADR-023 A.6), #category, #kind
(#identity by default, #value or #abstract), #type (#normal, #variable, #bytes or #variableByte,
#words or #variableWord, #weak, #immediate, #ephemeron, #compiledMethod; normalised to the corpus's
spelling; #weak read since slice WS-W2.1 for an identity class without #instVars and #ephemeron
since slice WS-W2.2 for an identity class, both refused until then since slice WS-W1.1, as tonel.rs
refused them), #instVars, #classVars and
#classInstVars (each entry of the class-side lists
one declaration of slice WS-B7.1's grammar, `[ form ] name [ ':=' rule ]` — 'Count', 'var Armed',
'local Cache := [ Dictionary new ]', 'dynamic Current := nil', 'once Default := [ self new ]' —,
read as a VariableDeclaration by declarationsIn: with tonel.rs's refusals, messages and positions
inside the entry, slice WS-B6.3), #fields, #equalityKey (nil when left out, for every field, the
inherited ones too), #constraints, #domain (value classes), #escapeSchema (an
EscapeSchemaDefinition), #exportProjection (an ExportProjectionDefinition) and #comment; every other
key is kept as data in extra — among them #exportDescriber (ADR-016 §4, A.2), which must be a name
and is answered by ClassDefinition >> exportDescriber. The structural rules of §1.7.1 are checked
here as the Rust reader checks them — distinct names, constraints naming declared fields, identity
classes without value keys, value classes without #instVars or a reference shape —, but for a key's
entry that is no declared field: it may name an inherited one, so it is refused here in a class
without a superclass alone, and else by PackageManager; every error is a ParseError with the Rust
reader's message and the line and column of the header dictionary (or of the malformed text). The
declaration primitives (classDefine, C.3) validate the semantics afterwards.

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
	^ #(#tag #delivery #fields #omitting #causalLimit #resumption #summary)
]

{ #category : #constants }
ClassDefinitionReader class >> projectionKeys [
	^ #(#fields #limits)
]

{ #category : #constants }
ClassDefinitionReader class >> instanceShapes [
	"The #type words with the corpus's spelling they normalise to; #weak read since slice WS-W2.1
	for an identity class without instance variables (weakInstanceVariablesMessage), #ephemeron
	since slice WS-W2.2 for an identity class (ADR-023 A.6, D.1)."
	^ #( #(normal normal) #(variable variable) #(bytes variableByte) #(variableByte variableByte) #(words variableWord) #(variableWord variableWord) #(weak weak) #(immediate immediate) #(ephemeron ephemeron) #(compiledMethod compiledMethod) )
]

{ #category : #constants }
ClassDefinitionReader class >> weakInstanceVariablesMessage [
	"ADR-023 A.6's refusal of named instance variables under #type #weak (slice WS-W2.1):
	tonel::WEAK_INSTANCE_VARIABLES_REFUSED's text, which the boot planner and the run-time
	definition give too — every slot of a weak object is weak, so a named one would be weak
	without saying so. A header shows its own #instVars only; the planner and Behavior
	primDefine: also refuse inherited ones."
	^ '#type #weak takes no named instance variable, its own or inherited: every slot of a weak object is weak; keep strong state in a class that holds a WeakArray in an instance variable, as WeakIdentitySet does'
]

{ #category : #constants }
ClassDefinitionReader class >> unsubclassableMessageFor: aSuperclassNameOrNil [
	"ADR-023 A.6's refusal of a class whose superclass is named aSuperclassNameOrNil, or nil:
	tonel::unsubclassable_message's text for WeakArray and Ephemeron, which take no subclass in
	M8 and are recognised by their names (tonel::UNSUBCLASSABLE_CLASSES; slice WS-W1.1), and since
	slice WS-K93 for UndefinedObject, True and False, which take none (the administrator's decision
	D190 (4): nil, true and false are the one instance of their class each). Boolean stays open."
	(#(#UndefinedObject #True #False) includes: aSuperclassNameOrNil) ifTrue: [ ^ aSuperclassNameOrNil asString , ' takes no subclass: nil, true and false are the one instance of their class each, by definition; a subclass''s instance would inherit isNil or ifTrue: answering as nil or a Boolean, while every inlined site and the identity test take it for another object; a class that wants their protocol copies it into a hierarchy of its own' ].
	aSuperclassNameOrNil == #WeakArray ifTrue: [ ^ 'WeakArray takes no subclass: the elements of a subclass would not be weak; keep a WeakArray in an instance variable, as WeakIdentitySet does' ].
	aSuperclassNameOrNil == #Ephemeron ifTrue: [ ^ 'Ephemeron takes no subclass: a subclass would hold its key strongly; keep Ephemerons in an instance variable, as WeakIdentityKeyDictionary does' ].
	^ nil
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
		^ self errorAt: position problem: 'unexpected text after the class header: only the header belongs here, not the whole file' ].
	^ definition
]

{ #category : #reading }
ClassDefinitionReader class >> categoryIn: aString [
	"The category that the dictionary before a method in a file names, a Symbol, or nil where it names none; a ParseError where the dictionary doesn't read."
	^ self new readCategory: aString
]

{ #category : #reading }
ClassDefinitionReader class >> keysIn: aString [
	"The keys of the dictionary before a method in a file, Symbols in their order; a ParseError where it doesn't read."
	^ self new readKeys: aString
]

{ #category : #reading }
ClassDefinitionReader class >> header: aString inPackage: aPackageName [
	"The Class header aString, which may have its comment before it, with #package naming aPackageName; the rest stays as it is written. An Error where it does not read."
	^ self new header: aString inPackage: aPackageName
]

{ #category : #reading }
ClassDefinitionReader class >> readPackage: aString [
	"The package record the text of a package.st declares (slice WS-K45; the mirror of mt_syntax::tonel's parse_package and package_header), a read-only Array { name. requires. comment. temporaries. classVariables. others }: name a Symbol, requires a read-only Array of Symbols, comment a String or nil (before the header or as #comment, never both), the policies #immutable — the default — or #classic, others the key -> datum Associations of #globals and of every key the reader does not interpret, in header order; or a ParseError with the Rust reader's message."
	^ self new readPackage: aString
]

{ #category : #reading }
ClassDefinitionReader >> begin: aString [
	source := aString.
	bytes := aString asByteArray.
	size := bytes size.
	position := 0
]

{ #category : #reading }
ClassDefinitionReader >> readCategory: aString [
	self begin: aString.
	headerStart := 0.
	^ self pairs: self headerPairs optionalName: #category
]

{ #category : #reading }
ClassDefinitionReader >> readKeys: aString [
	self begin: aString.
	headerStart := 0.
	^ (self headerPairs collect: [ :each | each key ]) asArray
]

{ #category : #reading }
ClassDefinitionReader >> header: aString inPackage: aPackageName [
	"Only the value of #package is another one then, or the pair is added after the last one."
	| value var end |
	self readHeader: aString.
	position := 0.
	self skipWhitespace.
	(self byteAt: position) = 34 ifTrue: [ self commentString ].
	self skipWhitespace.
	self identifier: '''Class'' or ''Extension'''.
	self skipWhitespace.
	self expect: 123 what: '''{'''.
	value := '''', (aPackageName asString copyReplaceAll: '''' with: ''''''), ''''.
	end := position.
	[ self skipWhitespace. (self byteAt: position) = 125 ] whileFalse: [ | key valueStart |
		(self byteAt: position) = 44 ifTrue: [
			position := position + 1.
			self skipWhitespace ].
		key := self stonValue.
		self skipWhitespace.
		self expect: 58 what: ''':'' after dictionary key'.
		self skipWhitespace.
		valueStart := position.
		self stonValue.
		key asSymbol == #package
			ifTrue: [ ^ (bytes decodeUtf8From: 1 to: valueStart), value, (bytes decodeUtf8From: position + 1 to: size) ]
			ifFalse: [ end := position ] ].
	^ (bytes decodeUtf8From: 1 to: end), ', #package : ', value, (bytes decodeUtf8From: end + 1 to: size)
]

{ #category : #reading }
ClassDefinitionReader >> readPackage: aString [
	"The whole read of a package.st: the comment, the keyword Package, the dictionary, the checks of tonel::package_header in its order, and nothing after but whitespace and comments."
	| leadingComment keywordStart keyword pairs name requires temporaries classVariables comment |
	source := aString.
	bytes := aString asByteArray.
	size := bytes size.
	position := 0.
	self skipWhitespace.
	leadingComment := (self byteAt: position) = 34 ifTrue: [ self commentString ] ifFalse: [ nil ].
	self skipWhitespace.
	keywordStart := position.
	keyword := self identifier: '''Package'''.
	keyword = 'Package' ifFalse: [ ^ self errorAt: keywordStart problem: '''Package'' expected, found "' , keyword , '"' ].
	self skipWhitespace.
	headerStart := position.
	pairs := self headerPairs.
	name := self pairs: pairs requiredName: #name.
	requires := self pairs: pairs nameList: #requires.
	(requires includes: name) ifTrue: [ ^ self headerError: 'package ' , name asString , ' requires itself' ].
	temporaries := self pairs: pairs policy: #temporaries.
	classVariables := self pairs: pairs policy: #classVariables.
	((self pairs: pairs at: #globals) isNil or: [ self isDictionary: (self pairs: pairs at: #globals) ]) ifFalse: [ self pairs: pairs nameList: #globals ].
	comment := self commentFrom: pairs leading: leadingComment.
	self skipWhitespaceAndComments.
	position < size ifTrue: [
		^ self errorAt: position problem: 'unexpected text after the package header (package.st holds only the header)' ].
	^ { name. requires asArray asReadOnlyCopy. comment. temporaries. classVariables. (self pairs: pairs unknownKeysBut: #(#name #requires #temporaries #classVariables #comment)) asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #'header keys' }
ClassDefinitionReader >> pairs: pairs policy: aKey [
	"A package's #temporaries or #classVariables policy (tonel::package_header): #immutable when absent or nil, else #immutable or #classic."
	| policy |
	policy := self pairs: pairs optionalName: aKey.
	policy isNil ifTrue: [ ^ #immutable ].
	(policy == #immutable or: [ policy == #classic ]) ifFalse: [
		^ self headerError: '#' , aKey asString , ' must be #immutable or #classic, found #' , policy asString ].
	^ policy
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
	"[ value, ... ] as { #array. items. spans }, spans the { start. end } byte offsets of each item
	in the header (the Rust reader's array_spans, which place an error inside a class-side
	declaration entry)."
	| items spans |
	self skipWhitespace.
	self expect: 91 what: '''[''' .
	items := OrderedCollection new.
	spans := OrderedCollection new.
	[ true ] whileTrue: [
		| itemStart |
		self skipWhitespace.
		(self byteAt: position) = 93 ifTrue: [
			position := position + 1.
			^ Array with: #array with: items with: spans ].
		items isEmpty ifFalse: [
			self expect: 44 what: ''','' or '']'' in STON array'.
			self skipWhitespace ].
		itemStart := position.
		items add: self stonValue.
		spans add: (Array with: itemStart with: position) ]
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
	^ aDatum isArray and: [ aDatum size = 3 and: [ (aDatum at: 1) == #array ] ]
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
	(ADR-014 §2, ADR-021 F.1; tonel::Header::declarations): each entry one declaration of B7.1's
	grammar (declarationOfEntry:), a problem reported with the Rust reader's words at the
	position inside the entry when the entry's text is in the header (a string or a quoted
	symbol), at the header dictionary otherwise."
	| datum spans declarations |
	datum := self pairs: pairs at: aKey.
	datum isNil ifTrue: [ ^ #() ].
	(self isStonArray: datum) ifFalse: [ ^ self headerError: '#' , aKey asString , ' must be an array of names, found ' , (self describe: datum) ].
	spans := (datum at: 3) asArray.
	declarations := OrderedCollection new.
	(datum at: 2) asArray doWithIndex: [ :each :index |
		| text |
		text := self nameOf: each.
		text isNil ifTrue: [
			self headerError: '#' , aKey asString , ' must contain symbols or strings, found ' , (self describe: each) ].
		declarations add: (self declarationOf: text asString in: aKey span: (spans at: index)) ].
	^ declarations asArray
]

{ #category : #'header keys' }
ClassDefinitionReader >> declarationOf: aString in: aKey span: aSpan [
	"One entry's VariableDeclaration (tonel::parse_class_side_entry), or the error naming the
	entry: the problem's offset inside the entry's text placed in the header — between the quotes
	of a string or a quoted symbol, after the # of a plain symbol —, capped at the entry's end. ADR-014, ADR-021 F.1."
	| content |
	content := self contentOf: aSpan.
	^ [ self class declarationOfEntry: aString ] on: ParseError do: [ :problem |
		| at |
		at := ((aSpan at: 2) > (aSpan at: 1) and: [ (content at: 2) > (content at: 1) ])
			ifTrue: [ ((content at: 1) + problem start) min: (content at: 2) ]
			ifFalse: [ headerStart ].
		self errorAt: at problem: '#' , aKey asString , ' entry ' , (self class debugStringOf: aString) , ' must be a variable name, optionally with a form (`var`, `local`, `dynamic`, `once`) before it and `:= rule` after it: ' , problem problem ]
]

{ #category : #'header keys' }
ClassDefinitionReader >> contentOf: aSpan [
	"The { start. end } of an entry's text in the header: inside the quotes of a string or a quoted
	symbol, after the # of a plain symbol (tonel::Header::declarations' content)."
	| start end |
	start := aSpan at: 1.
	end := aSpan at: 2.
	end <= start ifTrue: [ ^ aSpan ].
	((self byteAt: start) = 35 and: [ (self byteAt: start + 1) = 39 ]) ifTrue: [ ^ Array with: start + 2 with: end - 1 ].
	(self byteAt: start) = 35 ifTrue: [ ^ Array with: start + 1 with: end ].
	(self byteAt: start) = 39 ifTrue: [ ^ Array with: start + 1 with: end - 1 ].
	^ aSpan
]

{ #category : #declarations }
ClassDefinitionReader class >> declarationOfEntry: aString [
	"One class-side declaration entry (tonel::parse_class_side_entry): exactly one declaration of
	B7.1's grammar, as a VariableDeclaration; a ParseError over aString otherwise — the entry is
	empty, it declares more than one variable, or a problem of declarationsIn:."
	| declarations |
	declarations := self declarationsIn: aString.
	declarations isEmpty ifTrue: [ ^ self declarationError: 'the entry is empty' at: 0 in: aString ].
	declarations size > 1 ifTrue: [
		^ self
			declarationError: 'the entry declares more than one variable (' , (declarations at: 1) first name , ' and ' , (declarations at: 2) first name , '): one entry per variable'
			at: ((declarations at: 2) at: 2)
			in: aString ].
	^ declarations first first
]

{ #category : #declarations }
ClassDefinitionReader class >> declarationsIn: aString [
	"The class-side declarations of a declaration text by the grammar of ADR-021 F.1 (slice
	WS-B7.1; tonel::scan_declarations) — `[ form ] name [ ':=' rule ]`, repeated, separated by
	whitespace, form one of var, local, dynamic and once (a marker only when a name follows it),
	rule a block, a literal or a parenthesised expression, one expression the Parser reads — each
	answered as { the VariableDeclaration. the name's byte offset. the rule's byte offset or nil }.
	The refusals are the Rust reader's: a word that is not a variable name, a rule that is not a
	block, a literal or a parenthesised expression (a bare variable, a message), an unclosed or
	malformed rule, a rule that is several expressions or a return, a rule without a form, a rule on
	var, a block rule on dynamic, a once rule that is no block; the first is signalled as a ParseError
	over aString at the offset the Rust reader reports, with its message."
	| tokens declarations var index |
	tokens := [ Scanner tokensOf: aString ] on: ParseError do: [ :error |
		^ self declarationError: 'malformed declaration: ' , error problem at: error start in: aString ].
	declarations := OrderedCollection new.
	index := 1.
	[ (tokens at: index) kind == #eof ] whileFalse: [
		index := self declarationIn: aString tokens: tokens at: index into: declarations ].
	^ declarations asArray
]

{ #category : #declarations }
ClassDefinitionReader class >> declarationIn: aString tokens: tokens at: anIndex into: declarations [
	"Read one declaration from the token at anIndex, add it to declarations and answer the index of
	the token after it (scan_declarations' loop body)."
	| first marked form nameToken afterName name rule declaration |
	first := tokens at: anIndex.
	first kind == #identifier ifFalse: [
		^ self declarationError: (self debugStringOf: (self wordOf: aString at: first start)) , ' is not a variable name' at: first start in: aString ].
	marked := (VariableDeclaration markers includes: first text asSymbol) and: [ (tokens at: anIndex + 1) kind == #identifier ].
	form := marked ifTrue: [ first text asSymbol ] ifFalse: [ #constant ].
	nameToken := marked ifTrue: [ tokens at: anIndex + 1 ] ifFalse: [ first ].
	afterName := marked ifTrue: [ anIndex + 2 ] ifFalse: [ anIndex + 1 ].
	name := nameToken text.
	(self isVariableName: name) ifFalse: [
		^ self declarationError: (self debugStringOf: name) , ' is not a variable name' at: nameToken start in: aString ].
	rule := (tokens at: afterName) kind == #assign
		ifTrue: [ self ruleIn: aString tokens: tokens at: afterName + 1 name: name ]
		ifFalse: [ nil ].
	self checkForm: form rule: rule name: name at: nameToken start in: aString.
	declaration := VariableDeclaration name: name asSymbol form: form rule: (rule isNil ifTrue: [ nil ] ifFalse: [ rule at: 1 ]).
	declarations add: (Array with: declaration with: nameToken start with: (rule isNil ifTrue: [ nil ] ifFalse: [ rule at: 2 ])).
	^ rule isNil ifTrue: [ afterName ] ifFalse: [ rule at: 4 ]
]

{ #category : #declarations }
ClassDefinitionReader class >> ruleIn: aString tokens: tokens at: anIndex name: aName [
	"The rule after `name :=`, its first token at anIndex: { its source text. its byte offset. whether
	it is a block. the index of the token after it }, read and refused as scan_declarations does."
	| start last bytes ruleStart ruleEnd source statements |
	start := tokens at: anIndex.
	last := self ruleEndIn: aString tokens: tokens at: anIndex name: aName.
	last isNil ifTrue: [
		^ self declarationError: 'the rule of ' , aName , ' is not closed: ' , (self debugStringOf: (self restOf: aString from: start start)) at: start start in: aString ].
	bytes := aString asByteArray.
	ruleStart := start start.
	ruleEnd := (tokens at: last) end.
	source := bytes decodeUtf8From: ruleStart + 1 to: ruleEnd.
	statements := [ (Parser parseDoIt: source) statements ] on: ParseError do: [ :error |
		^ self declarationError: 'malformed rule of ' , aName , ': ' , error problem at: ruleStart + error start in: aString ].
	statements size = 1 ifFalse: [
		^ self declarationError: 'the rule of ' , aName , ' must be one expression: ' , (self debugStringOf: source) at: ruleStart in: aString ].
	statements first isReturnNode ifTrue: [
		^ self declarationError: 'the rule of ' , aName , ' cannot be a return' at: ruleStart + statements first start in: aString ].
	^ Array with: source with: ruleStart with: start kind == #leftBracket with: last + 1
]

{ #category : #declarations }
ClassDefinitionReader class >> ruleEndIn: aString tokens: tokens at: anIndex name: aName [
	"The index of the rule's last token — the bracket closing a block, a literal array, a byte array
	or a parenthesised expression, the literal itself, or the number after a negating - —, nil for
	an unclosed bracket; the refusal of anything else (scan_declarations' match on the rule's
	first token)."
	| start kind next |
	start := tokens at: anIndex.
	kind := start kind.
	next := tokens at: (anIndex + 1 min: tokens size).
	(kind == #leftBracket or: [ kind == #byteArrayOpen ]) ifTrue: [ ^ self matching: tokens from: anIndex opens: #(#leftBracket #byteArrayOpen) close: #rightBracket ].
	(kind == #leftParen or: [ kind == #literalArrayOpen ]) ifTrue: [ ^ self matching: tokens from: anIndex opens: #(#leftParen #literalArrayOpen) close: #rightParen ].
	(#(#integer #float #scaledDecimal #string #symbol #character) includes: kind) ifTrue: [ ^ anIndex ].
	(kind == #identifier and: [ #('nil' 'true' 'false') includes: start text ]) ifTrue: [ ^ anIndex ].
	(kind == #binary and: [ start text = '-' and: [ (#(#integer #float #scaledDecimal) includes: next kind) and: [ next start = start end ] ] ])
		ifTrue: [ ^ anIndex + 1 ].
	kind == #eof ifTrue: [
		^ self declarationError: 'a rule is expected after `' , aName , ' :=`' at: start start in: aString ].
	^ self
		declarationError: 'the rule of ' , aName , ' must be a block, a literal or a parenthesised expression, found ' , (self debugStringOf: (self wordOf: aString at: start start)) , ' (write `(' , (self restOf: aString from: start start) , ')` around a message or a variable)'
		at: start start
		in: aString
]

{ #category : #declarations }
ClassDefinitionReader class >> matching: tokens from: anIndex opens: openKinds close: aKind [
	"The index of the token closing the bracket opened at anIndex, counting the openKinds against
	aKind; nil when the text ends first (tonel's matching)."
	| var depth |
	depth := 0.
	anIndex to: tokens size do: [ :index |
		| kind |
		kind := (tokens at: index) kind.
		kind == #eof ifTrue: [ ^ nil ].
		(openKinds includes: kind)
			ifTrue: [ depth := depth + 1 ]
			ifFalse: [
				kind == aKind ifTrue: [
					depth := depth - 1.
					depth = 0 ifTrue: [ ^ index ] ] ] ].
	^ nil
]

{ #category : #declarations }
ClassDefinitionReader class >> checkForm: aForm rule: aRuleOrNil name: aName at: aNameOffset in: aString [
	"The forms read their rules differently (ADR-021 F.1): refuse what has no reading, at the rule
	(scan_declarations). A once without a rule is read only after a first store (§4.9.4). ADR-014, ADR-012."
	| at |
	at := aRuleOrNil isNil ifTrue: [ aNameOffset ] ifFalse: [ aRuleOrNil at: 2 ].
	(aForm == #constant and: [ aRuleOrNil notNil ]) ifTrue: [
		^ self declarationError: 'a rule needs a form: declare `local ' , aName , ' := ...`, `dynamic ' , aName , ' := ...` or `once ' , aName , ' := ...`' at: at in: aString ].
	(aForm == #var and: [ aRuleOrNil notNil ]) ifTrue: [
		^ self declarationError: 'a `var` variable takes no rule: give ' , aName , ' its value in the class-side initialize' at: at in: aString ].
	(aForm == #dynamic and: [ aRuleOrNil notNil and: [ aRuleOrNil at: 3 ] ]) ifTrue: [
		^ self declarationError: 'the rule of the dynamic binding ' , aName , ' is its default value, not a block: write a literal or a parenthesised expression' at: at in: aString ].
	(aForm == #once and: [ aRuleOrNil notNil and: [ (aRuleOrNil at: 3) not ] ]) ifTrue: [
		^ self declarationError: 'the rule of the once binding ' , aName , ' must be a block, evaluated in the reading process' at: at in: aString ]
]

{ #category : #declarations }
ClassDefinitionReader class >> declarationError: aString at: anOffset in: aText [
	"A problem of a declaration text at the byte offset anOffset (tonel::DeclarationError)."
	^ (ParseError problem: aString start: anOffset end: anOffset in: aText) signal
]

{ #category : #declarations }
ClassDefinitionReader class >> wordOf: aString at: anOffset [
	"The whitespace-delimited word of aString around the byte offset anOffset, for messages
	(tonel::word_at)."
	| bytes size var start var end |
	bytes := aString asByteArray.
	size := bytes size.
	start := anOffset min: size.
	end := start.
	[ start > 0 and: [ (self isWhitespaceByte: (bytes at: start)) not ] ] whileTrue: [ start := start - 1 ].
	[ end < size and: [ (self isWhitespaceByte: (bytes at: end + 1)) not ] ] whileTrue: [ end := end + 1 ].
	^ bytes decodeUtf8From: start + 1 to: end
]

{ #category : #declarations }
ClassDefinitionReader class >> restOf: aString from: anOffset [
	"The text of aString from the byte offset anOffset on, its trailing whitespace trimmed."
	| bytes var end |
	bytes := aString asByteArray.
	end := bytes size.
	[ end > anOffset and: [ self isWhitespaceByte: (bytes at: end) ] ] whileTrue: [ end := end - 1 ].
	^ bytes decodeUtf8From: anOffset + 1 to: end
]

{ #category : #declarations }
ClassDefinitionReader class >> isWhitespaceByte: aByte [
	"ASCII whitespace as char::is_whitespace sees it: tab, LF, VT, FF, CR and space."
	^ (aByte between: 9 and: 13) or: [ aByte = 32 ]
]

{ #category : #declarations }
ClassDefinitionReader class >> debugStringOf: aString [
	"aString as Rust's Debug formats a str, which the Rust reader's messages quote ({:?}): in
	double quotes, a double quote and a backslash escaped, tab, LF and CR as \t, \n and \r, NUL as
	\0 and every other control character as \u{hex}."
	| builder |
	builder := StringBuilder new.
	builder nextPut: $".
	aString do: [ :each |
		| code |
		code := each codePoint.
		(each = $" or: [ each = $\ ])
			ifTrue: [ builder nextPut: $\; nextPut: each ]
			ifFalse: [
				code = 9 ifTrue: [ builder nextPutAll: '\t' ] ifFalse: [
				code = 10 ifTrue: [ builder nextPutAll: '\n' ] ifFalse: [
				code = 13 ifTrue: [ builder nextPutAll: '\r' ] ifFalse: [
				code = 0 ifTrue: [ builder nextPutAll: '\0' ] ifFalse: [
				(code < 32 or: [ code = 127 ])
					ifTrue: [ builder nextPutAll: '\u{'; nextPutAll: (code printString: 16) asLowercase; nextPut: $} ]
					ifFalse: [ builder nextPut: each ] ] ] ] ] ] ].
	builder nextPut: $".
	^ builder contents
]

{ #category : #declarations }
ClassDefinitionReader class >> isVariableName: aString [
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
	"The checks of tonel::class_header, in its order, then the value. ADR-012, ADR-014, ADR-021 F.1."
	| name superclassName kind type instanceVariables classVariables classInstanceVariables fields constraints domain equalityKey schema projection comment category |
	name := self pairs: pairs requiredName: #name.
	(self pairs: pairs has: #superclass) ifFalse: [ ^ self headerError: 'missing header key #superclass (write nil for the root)' ].
	superclassName := self pairs: pairs optionalName: #superclass.
	"ADR-023 A.6 (slice WS-W1.1): WeakArray and Ephemeron take no subclass in M8; since slice
	WS-K93 (D190 (4)) UndefinedObject, True and False take none."
	(self class unsubclassableMessageFor: superclassName) ifNotNil: [ :refusal | ^ self headerError: refusal ].
	kind := self kindFrom: pairs.
	type := self typeFrom: pairs.
	instanceVariables := self pairs: pairs nameList: #instVars.
	instanceVariables do: [ :each |
		(each asString anySatisfy: [ :character | character isSeparator ]) ifTrue: [
			^ self headerError: '#instVars entry ' , (self class debugStringOf: each asString) , ' is not a variable name (an instance variable is always mutable and takes no rule; `var` marks temporaries and class-side variables, `local`, `dynamic` and `once` class-side variables only)' ] ].
	classVariables := self pairs: pairs declarations: #classVars.
	classInstanceVariables := self pairs: pairs declarations: #classInstVars.
	fields := self pairs: pairs nameList: #fields.
	constraints := self pairs: pairs namePairs: #constraints.
	domain := self pairs: pairs optionalName: #domain.
	equalityKey := (self pairs: pairs has: #equalityKey)
		ifTrue: [ self pairs: pairs nameList: #equalityKey ]
		ifFalse: [ nil ].
	kind == #identity
		ifTrue: [
			#(#fields #equalityKey #constraints #domain) do: [ :each |
				(self pairs: pairs has: each) ifTrue: [
					^ self headerError: '#' , each asString , ' is only allowed with #kind : #value or #abstract' ] ].
			"ADR-023 A.6: #weak and #ephemeron are read for an identity class since slices WS-W2.1
			and WS-W2.2 (refused until then, slice WS-W1.1); a value class meets the older refusal
			below. A weak class names no slot (slice WS-W2.1)."
			(type == #weak and: [ instanceVariables notEmpty ]) ifTrue: [ ^ self headerError: self class weakInstanceVariablesMessage ].
			self checkDistinct: instanceVariables in: #instVars ]
		ifFalse: [
			(self pairs: pairs has: #instVars) ifTrue: [ ^ self headerError: 'a value class declares #fields, not #instVars' ].
			(type == #weak or: [ type == #ephemeron or: [ type == #compiledMethod ] ]) ifTrue: [
				^ self headerError: 'a value class cannot have the #type ' , (self pairs: pairs optionalName: #type) asString ].
			self checkDistinct: fields in: #fields.
			equalityKey isNil ifFalse: [
				self checkDistinct: equalityKey in: #equalityKey.
				"An entry may name an inherited field (§1.7.1), which this header does not show; a root
				inherits nothing."
				superclassName isNil ifTrue: [
					equalityKey do: [ :each |
						(fields includes: each) ifFalse: [ ^ self headerError: '#equalityKey entry #' , each asString , ' is not a declared field' ] ] ] ].
			constraints do: [ :each |
				(fields includes: each key) ifFalse: [ ^ self headerError: '#constraints entry #' , each key asString , ' is not a declared field' ] ] ].
	self checkDistinct: (classVariables collect: [ :each | each name ]) in: #classVars.
	self checkDistinct: (classInstanceVariables collect: [ :each | each name ]) in: #classInstVars.
	schema := self escapeSchemaFrom: pairs.
	projection := self exportProjectionFrom: pairs.
	"ADR-016 §4, ADR-021 A.2: a describer's selector is read and kept as data, never run — in
	extra, where ClassDefinition >> exportDescriber finds it (ClassDef::export_describer)."
	self pairs: pairs optionalName: #exportDescriber.
	comment := self commentFrom: pairs leading: leadingComment.
	category := self pairs: pairs optionalText: #category.
	^ ClassDefinition
		name: name
		superclassName: superclassName
		kind: kind
		type: type
		instanceVariables: instanceVariables
		classVariables: classVariables
		classInstanceVariables: classInstanceVariables
		category: category
		comment: comment
		fields: fields
		equalityKey: equalityKey
		constraints: constraints
		domain: domain
		escapeSchema: schema
		exportProjection: projection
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
		resumption: (self pairs: schemaPairs optionalName: #resumption)
		summary: (self pairs: schemaPairs namePairs: #summary)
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
