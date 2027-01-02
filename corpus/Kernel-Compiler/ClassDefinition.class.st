"I am a Tonel class header read into a value (ADR-021 B.1; ADR-004; the mirror of
mt_syntax::tonel::ClassDef without its methods): what ClassDefinitionReader answers for Class { ... }
and Extension { ... }, and what the classifier of §28.6.1 (ADR-021 C.4) and the definition
primitives (classDefine, C.3) take as their input from slice WS-C8.2 on.

headerKind is #class or #extension; an extension has only its name. name and superclassName are
Symbols (superclassName nil for the root). kind is #identity (the default), #value or #abstract.
type is the instance shape, normalised to the corpus's spelling: #normal, #variable, #variableByte
(also written #bytes), #variableWord (#words), #weak, #immediate, #ephemeron or #compiledMethod.
instanceVariables is a read-only Array of Symbols; classVariables and classInstanceVariables are
read-only Arrays of VariableDeclarations, each with its form — #constant, #var, #local, #dynamic or
#once (F.1) — and its rule; classSideForms answers their { name. form } pairs in the shape of the
metaclass's declarations record and formOf: one name's form. category is the String of the
header (or nil), comment the leading comment or #comment. For a value class: fields (Symbols),
equalityKey (Symbols, or nil when the header names none: every field, the inherited ones included,
which a header does not show), constraints (field -> constraint Associations: the
vocabulary #number #integer #text #value #identity) and domain (the privileged domain Symbol of
§1.8, or nil). escapeSchema is an EscapeSchemaDefinition or nil, exportProjection an
ExportProjectionDefinition or nil, and extra keeps every header key the reader does not interpret
as key -> datum Associations (#package, #exportDescriber — whose selector exportDescriber
answers —, ...), where a STON datum is nil, true,
false, an Integer, a String, a Symbol, a read-only Array of data, or a dictionary as a read-only
Array of key -> datum Associations. The structural rules of §1.7.1 the reader checks before I exist:
distinct names, constraints naming declared fields, no value keys on an identity class, no #instVars
on a value class. An equality key may name inherited fields, so whether its entries are fields is
PackageManager's to say, which knows the superclass."
Class {
	#name : #ClassDefinition,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #headerKind, #name, #superclassName, #kind, #type, #instanceVariables, #classVariables, #classInstanceVariables, #category, #comment, #fields, #equalityKey, #constraints, #domain, #escapeSchema, #exportProjection, #extra ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
ClassDefinition class >> extensionNamed: aSymbol [
	"The definition an Extension { #name : ... } header reads into."
	^ self basicNew
		setHeaderKind: #extension
			name: aSymbol
			superclassName: nil
			kind: #identity
			type: #normal
			instanceVariables: #()
			classVariables: #()
			classInstanceVariables: #()
			category: nil
			comment: nil
			fields: #()
			equalityKey: nil
			constraints: #()
			domain: nil
			escapeSchema: nil
			exportProjection: nil
			extra: #();
		complete
]

{ #category : #'instance creation' }
ClassDefinition class >> name: aSymbol superclassName: aSuperclassName kind: aKind type: aType instanceVariables: instanceVariableNames classVariables: classVariableDeclarations classInstanceVariables: classInstanceVariableDeclarations category: aCategory comment: aComment fields: fieldNames equalityKey: keyNames constraints: constraintPairs domain: aDomain escapeSchema: aSchemaOrNil exportProjection: aProjectionOrNil extra: extraPairs [
	"The definition a Class { ... } header reads into; every collection is copied read-only."
	^ self basicNew
		setHeaderKind: #class
			name: aSymbol
			superclassName: aSuperclassName
			kind: aKind
			type: aType
			instanceVariables: instanceVariableNames asArray asReadOnlyCopy
			classVariables: classVariableDeclarations asArray asReadOnlyCopy
			classInstanceVariables: classInstanceVariableDeclarations asArray asReadOnlyCopy
			category: aCategory
			comment: aComment
			fields: fieldNames asArray asReadOnlyCopy
			equalityKey: (keyNames isNil ifTrue: [ nil ] ifFalse: [ keyNames asArray asReadOnlyCopy ])
			constraints: constraintPairs asArray asReadOnlyCopy
			domain: aDomain
			escapeSchema: aSchemaOrNil
			exportProjection: aProjectionOrNil
			extra: extraPairs asArray asReadOnlyCopy;
		complete
]

{ #category : #initialization }
ClassDefinition >> setHeaderKind: aHeaderKind name: aSymbol superclassName: aSuperclassName kind: aKind type: aType instanceVariables: instanceVariableNames classVariables: classVariableDeclarations classInstanceVariables: classInstanceVariableDeclarations category: aCategory comment: aComment fields: fieldNames equalityKey: keyNames constraints: constraintPairs domain: aDomain escapeSchema: aSchemaOrNil exportProjection: aProjectionOrNil extra: extraPairs [
	headerKind := aHeaderKind.
	name := aSymbol.
	superclassName := aSuperclassName.
	kind := aKind.
	type := aType.
	instanceVariables := instanceVariableNames.
	classVariables := classVariableDeclarations.
	classInstanceVariables := classInstanceVariableDeclarations.
	category := aCategory.
	comment := aComment.
	fields := fieldNames.
	equalityKey := keyNames.
	constraints := constraintPairs.
	domain := aDomain.
	escapeSchema := aSchemaOrNil.
	exportProjection := aProjectionOrNil.
	extra := extraPairs
]

{ #category : #accessing }
ClassDefinition >> headerKind [
	"#class or #extension."
	^ headerKind
]

{ #category : #accessing }
ClassDefinition >> name [
	^ name
]

{ #category : #accessing }
ClassDefinition >> superclassName [
	"The superclass's name, nil for the root."
	^ superclassName
]

{ #category : #accessing }
ClassDefinition >> kind [
	"#identity, #value or #abstract."
	^ kind
]

{ #category : #accessing }
ClassDefinition >> type [
	"The instance shape: #normal, #variable, #variableByte, #variableWord, #weak, #immediate,
	#ephemeron or #compiledMethod."
	^ type
]

{ #category : #accessing }
ClassDefinition >> instanceVariables [
	"The instance variable names, Symbols in a read-only Array."
	^ instanceVariables
]

{ #category : #accessing }
ClassDefinition >> classVariables [
	"The #classVars declarations, VariableDeclarations in a read-only Array."
	^ classVariables
]

{ #category : #accessing }
ClassDefinition >> classInstanceVariables [
	"The #classInstVars declarations, VariableDeclarations in a read-only Array."
	^ classInstanceVariables
]

{ #category : #accessing }
ClassDefinition >> classVariableNames [
	"The class variable names without their forms, a fresh Array of Symbols."
	^ classVariables collect: [ :each | each name ]
]

{ #category : #accessing }
ClassDefinition >> classInstanceVariableNames [
	"The class-side instance variable names without their forms, a fresh Array of Symbols."
	^ classInstanceVariables collect: [ :each | each name ]
]

{ #category : #accessing }
ClassDefinition >> category [
	^ category
]

{ #category : #accessing }
ClassDefinition >> comment [
	^ comment
]

{ #category : #accessing }
ClassDefinition >> fields [
	"The fields a value class declares, Symbols in a read-only Array; the inherited ones are its
	superclasses'."
	^ fields
]

{ #category : #accessing }
ClassDefinition >> equalityKey [
	"The equality key a value class's header names, Symbols in a read-only Array, or nil when it
	names none: the key is then every representation field in declaration order, the inherited ones
	first (§1.7.1; PackageManager class >> equalityKeyOfDefinition:superclass:)."
	^ equalityKey
]

{ #category : #accessing }
ClassDefinition >> constraints [
	"field -> constraint Associations in header order, a read-only Array."
	^ constraints
]

{ #category : #accessing }
ClassDefinition >> constraintFor: aFieldName [
	"The constraint Symbol declared for a field, or nil."
	| pair |
	pair := constraints detect: [ :each | each key == aFieldName ] ifNone: [ nil ].
	^ pair isNil ifTrue: [ nil ] ifFalse: [ pair value ]
]

{ #category : #accessing }
ClassDefinition >> domain [
	"The privileged equality domain (#numeric, #text, #symbol, #bytes, #character), or nil."
	^ domain
]

{ #category : #accessing }
ClassDefinition >> escapeSchema [
	"An EscapeSchemaDefinition, or nil."
	^ escapeSchema
]

{ #category : #accessing }
ClassDefinition >> exportProjection [
	"An ExportProjectionDefinition, or nil."
	^ exportProjection
]

{ #category : #accessing }
ClassDefinition >> extra [
	"The uninterpreted header keys as key -> datum Associations, a read-only Array."
	^ extra
]

{ #category : #accessing }
ClassDefinition >> extraAt: aKey [
	"The datum of an uninterpreted key, or nil."
	| pair |
	pair := extra detect: [ :each | each key == aKey ] ifNone: [ nil ].
	^ pair isNil ifTrue: [ nil ] ifFalse: [ pair value ]
]

{ #category : #accessing }
ClassDefinition >> exportDescriber [
	"The selector #exportDescriber names (ADR-016 §4, ADR-021 A.2: read and kept as data, never
	run; ClassDef::export_describer), a Symbol, or nil."
	^ (self extraAt: #exportDescriber) ifNotNil: [ :datum | datum asSymbol ]
]

{ #category : #accessing }
ClassDefinition >> classSideForms [
	"The { name. form } pairs of the class-side declarations with a form, the class variables first,
	each list in header order — a constant has none —: the shape of the metaclass's declarations
	record (Class >> classSideDeclarations, ClassDef::class_side), which a header read back from
	the class must reproduce (ADR-021 B.4's headers leg)."
	^ ((classVariables , classInstanceVariables) reject: [ :each | each isConstant ])
		collect: [ :each | Array with: each name with: each form ]
]

{ #category : #accessing }
ClassDefinition >> formOf: aSymbol [
	"The form of the class-side variable aSymbol — #constant, #var, #local, #dynamic or #once —,
	or nil when the header declares no such class-side variable (ClassDef::form_of)."
	(classVariables , classInstanceVariables) do: [ :each | each name == aSymbol ifTrue: [ ^ each form ] ].
	^ nil
]

{ #category : #accessing }
ClassDefinition >> slotNames [
	"The names of an instance's own slots: the fields of a value class, the instance variables
	otherwise (ClassDef::slot_names)."
	^ self isValueClass ifTrue: [ fields ] ifFalse: [ instanceVariables ]
]

{ #category : #testing }
ClassDefinition >> isExtension [
	^ headerKind == #extension
]

{ #category : #testing }
ClassDefinition >> isValueClass [
	"Whether the class is a value or abstract value class (ClassDef::is_value_class)."
	^ kind == #value or: [ kind == #abstract ]
]

{ #category : #testing }
ClassDefinition >> declaresVar: aSymbol [
	"Whether a class-side variable is declared with the marker var (ClassDef::declares_var)."
	^ (classVariables anySatisfy: [ :each | each isVar and: [ each name == aSymbol ] ])
		or: [ classInstanceVariables anySatisfy: [ :each | each isVar and: [ each name == aSymbol ] ] ]
]

{ #category : #printing }
ClassDefinition >> printOn: aStream [
	aStream nextPutAll: 'ClassDefinition('; nextPutAll: name asString.
	self isExtension
		ifTrue: [ aStream nextPutAll: ' extension' ]
		ifFalse: [ aStream nextPutAll: ' < '; nextPutAll: (superclassName isNil ifTrue: [ 'nil' ] ifFalse: [ superclassName asString ]); space; print: kind ].
	aStream nextPut: $)
]

{ #category : #testing }
ClassDefinition class >> isComment: aStringOrNil like: anotherOrNil [
	"Whether two comments are the same but for their line ends, CRLF or LF."
	| crlf |
	(aStringOrNil isNil or: [ anotherOrNil isNil ]) ifTrue: [ ^ aStringOrNil == anotherOrNil ].
	aStringOrNil = anotherOrNil ifTrue: [ ^ true ].
	crlf := String with: Character cr with: Character lf.
	^ (aStringOrNil copyReplaceAll: crlf with: Character lf asString) = (anotherOrNil copyReplaceAll: crlf with: Character lf asString)
]

{ #category : #testing }
ClassDefinition >> saysTheSameAs: aClassDefinition [
	"Whether a header that reads as aClassDefinition defines what I do, however the two are written. = asks more: a value compares
	the Arrays in its fields by identity, and the order of two keys counts there."
	^ self saysTheSameAs: aClassDefinition leavingOut: #()
]

{ #category : #testing }
ClassDefinition >> saysTheSameAs: aClassDefinition leavingOut: someKeys [
	"saysTheSameAs: without the header keys someKeys among those that the reader doesn't interpret (extra). The line ends of a comment are its form, which a checkout on Windows changes."
	^ (#(#headerKind #name #superclassName #kind #type #instanceVariables #classVariables #classInstanceVariables #category #fields #equalityKey #constraints #domain #escapeSchema #exportProjection)
		allSatisfy: [ :each | self datum: (self perform: each) saysTheSameAs: (aClassDefinition perform: each) ])
		and: [ (self class isComment: comment like: aClassDefinition comment) and: [ self
			datum: ((extra ifNil: [ #() ]) reject: [ :each | someKeys includes: each key ])
			saysTheSameAs: ((aClassDefinition extra ifNil: [ #() ]) reject: [ :each | someKeys includes: each key ]) ] ]
]

{ #category : #private }
ClassDefinition >> datum: aDatum saysTheSameAs: anotherDatum [
	"Whether two things that a header gives are the same: the pairs of a dictionary in any order, the elements of an Array in theirs."
	| schema |
	aDatum == anotherDatum ifTrue: [ ^ true ].
	schema := (aDatum isKindOf: EscapeSchemaDefinition)
		ifTrue: [ #(#tag #delivery #fields #omitting #causalLimit #resumption #summary #extra) ]
		ifFalse: [ (aDatum isKindOf: ExportProjectionDefinition) ifTrue: [ #(#fields #limits #extra) ] ifFalse: [ nil ] ].
	schema isNil ifFalse: [
		^ aDatum class == anotherDatum class and: [ schema allSatisfy: [ :each | self datum: (aDatum perform: each) saysTheSameAs: (anotherDatum perform: each) ] ] ].
	(aDatum isArray and: [ anotherDatum isArray ]) ifFalse: [ ^ aDatum = anotherDatum ].
	aDatum size = anotherDatum size ifFalse: [ ^ false ].
	(aDatum notEmpty and: [ { aDatum. anotherDatum } allSatisfy: [ :each | each allSatisfy: [ :pair | pair isKindOf: Association ] ] ]) ifTrue: [
		^ aDatum allSatisfy: [ :pair |
			anotherDatum anySatisfy: [ :other | pair key = other key and: [ self datum: pair value saysTheSameAs: other value ] ] ] ].
	^ (1 to: aDatum size) allSatisfy: [ :at | self datum: (aDatum at: at) saysTheSameAs: (anotherDatum at: at) ]
]
