"I am the classification of a proposed class header edit (ADR-021 C.4; spec §28.6.1, §1.10,
§19.11.12; slice WS-C8.2): what PackageManager classify:against: answers as a dry run, and what a
refused ClassUpdate or new version carries (CodeChangeRefusal classification), so that a tool
shows what a save would do before it is sent. kind is one of Classification kinds:

- #noChange: the header reads as the class is — its own header, as ToolSession definitionOf:
  renders it, is no change;
- #ordinary: only ordinary properties change — the comment, the category, the package when the
  new package's temporaries and class-variables policies equal the old one's, class variables
  added with their forms — and the edit applies in place (ClassUpdate, Class >> primUpdate:,
  #classChanged);
- #layoutChanging: the instance variables of an ordinary class change, and nothing else that
  its descriptor depends on — the edit applies in place, to the class and to every object
  of it and of the classes below it that exists (ClassUpdate; §28.3, D274);
- #descriptorChanging: a property the class's descriptor, layout, schema or compiled methods
  depend on changes — the superclass, the kind, the type, instance variables where something stands in the way of #layoutChanging, a value class's
  fields, equality key or constraints, an exception's escape schema, the export projection, a class
  variable removed or its form or rule changed, the class-side instance variables, the package
  when its policies differ —, which is never applied to the existing class (§28.6.1): a new
  version (ClassSave newVersion: true, §28.6.2) or nothing;
- #refused: a property 0.1 never changes — the name (a rename: define the new class, remove the
  old), #domain (§1.8), Object as the superclass (§1's roots), a package the image has no
  record of, a type no class defined at run time may have, anything beyond the comment and the
  category of a class of the kernel's packages (Kernel-*, System, SUnit).

properties are the properties that decide the kind, a read-only Array of Symbols in the order of
PackageManager classifiedProperties: #name, #superclass, #kind, #type, #instanceVariables, #fields,
#equalityKey, #constraints, #domain, #escapeSchema, #exportProjection, #classVariables,
#classInstanceVariables, #package, #category, #comment — empty for #noChange. newVersionPossible
answers whether the new-version workflow may apply the header: the header is not refused, the
class is no class of the kernel's packages, it has no subclasses (D37 question 12: their versions
would stay under the retired class) and its methods' sources are in the image (the workflow
recompiles them). subclasses are the names of the subclasses that make a new version impossible,
sorted (a former version or a removed class does not count), and text says why, for the
browser. newVersionPossible is false too where the objects of the class are kept beside the image (a
subclass of RemoteObject): a new version is offered to nobody there, and whoever asks for one in so
many words (ClassSave newVersion: true) gets it with a warning. reason is what keeps a change of the
variables, or of such a class, from being made in place, as a sentence that says what to do, nil
where nothing of the kind does. objects is how many objects a #layoutChanging edit reaches, nil
where nobody counted them (the dry run does; some of them may be garbage). changes are the
VariableChanges of a #layoutChanging edit, and of one that is refused only because nobody has said
whether a variable that comes is one that goes (isOpen), nil for every other. A value of Symbols, a
Boolean, Strings, read-only Arrays of Symbols and a value of such, so I cross every boundary as data."
Class {
	#name : #Classification,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #properties, #newVersionPossible, #subclasses, #text, #reason, #changes ],
	#category : 'System'
}

{ #category : #constants }
Classification class >> kinds [
	"Every kind a classification may have (ADR-021 C.4), from the least to the most consequential."
	^ #(#noChange #ordinary #layoutChanging #descriptorChanging #refused)
]

{ #category : #'instance creation' }
Classification class >> kind: aKind properties: aCollection newVersionPossible: aBoolean subclasses: names text: aString [
	"The classification without a reason and changes of variables."
	^ self kind: aKind properties: aCollection newVersionPossible: aBoolean subclasses: names text: aString reason: nil changes: nil
]

{ #category : #'instance creation' }
Classification class >> kind: aKind properties: aCollection newVersionPossible: aBoolean subclasses: names text: aString reason: aStringOrNil changes: aVariableChangesOrNil [
	"The classification with every field given; the collections are copied into read-only Arrays
	of Symbols. InvalidArgument for a kind outside kinds."
	(self kinds includes: aKind) ifFalse: [ ^ InvalidArgument signal: 'a classification kind is one of ', self kinds printString ].
	^ self basicNew
		setKind: aKind
			properties: (aCollection asArray collect: [ :each | each asSymbol ]) asReadOnlyCopy
			newVersionPossible: aBoolean == true
			subclasses: (names asArray collect: [ :each | each asSymbol ]) asReadOnlyCopy
			text: aString asString
			reason: aStringOrNil
			changes: aVariableChangesOrNil;
		complete
]

{ #category : #initialization }
Classification >> setKind: aKind properties: anArray newVersionPossible: aBoolean subclasses: names text: aString reason: aStringOrNil changes: aVariableChangesOrNil [
	kind := aKind.
	properties := anArray.
	newVersionPossible := aBoolean.
	subclasses := names.
	text := aString.
	reason := aStringOrNil.
	changes := aVariableChangesOrNil
]

{ #category : #accessing }
Classification >> kind [
	"One of Classification kinds."
	^ kind
]

{ #category : #accessing }
Classification >> properties [
	"The properties that decide the kind, a read-only Array of Symbols (empty for #noChange)."
	^ properties
]

{ #category : #accessing }
Classification >> newVersionPossible [
	"Whether a new version may apply the header and is offered (ClassSave newVersion: true; the
	class comment says where one is made and not offered)."
	^ newVersionPossible
]

{ #category : #accessing }
Classification >> subclasses [
	"The names of the subclasses that make a new version impossible, a sorted read-only Array."
	^ subclasses
]

{ #category : #accessing }
Classification >> text [
	"Why, as a sentence for the browser."
	^ text
]

{ #category : #accessing }
Classification >> reason [
	"What keeps the change from being made in place and what to do instead, or nil (the class comment)."
	^ reason
]

{ #category : #accessing }
Classification >> objects [
	"How many objects a #layoutChanging edit reaches, or nil where nobody counted them."
	^ changes isNil ifTrue: [ nil ] ifFalse: [ changes count ]
]

{ #category : #accessing }
Classification >> changes [
	"The VariableChanges, or nil (the class comment)."
	^ changes
]

{ #category : #testing }
Classification >> isNoChange [
	^ kind == #noChange
]

{ #category : #testing }
Classification >> isOrdinary [
	^ kind == #ordinary
]

{ #category : #testing }
Classification >> isLayoutChanging [
	"Whether the edit changes the instance variables of the class and of the objects that exist."
	^ kind == #layoutChanging
]

{ #category : #testing }
Classification >> isDescriptorChanging [
	^ kind == #descriptorChanging
]

{ #category : #testing }
Classification >> isRefused [
	^ kind == #refused
]

{ #category : #testing }
Classification >> includes: aProperty [
	"Whether aProperty is among the properties that decide the kind."
	^ properties includes: aProperty
]

{ #category : #printing }
Classification >> printOn: aStream [
	aStream nextPutAll: 'Classification('; print: kind.
	properties isEmpty ifFalse: [ aStream space; print: properties ].
	aStream nextPut: $)
]
