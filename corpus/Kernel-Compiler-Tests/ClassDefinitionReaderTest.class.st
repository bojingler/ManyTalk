"ClassDefinitionReader against the header tests of mt_syntax::tonel (ADR-021 B.1, B.6; slice
WS-B6.1): a value class with every header key, an identity class with its variables and shape (and
every shape word), the root, an abstract value class, an exception class with its escape schema and
a class with an export projection, the var markers of the class-side declarations and the form
markers of ADR-021 F.1 with their rules, an extension header, the uninterpreted keys kept as data,
the STON subset, and every header error with the Rust reader's message, its line and column — plus
the rule the reader adds: headers only, never a file with methods. Since slice WS-B6.3 the
class-side declarations follow slice WS-B7.1's grammar exactly as tonel.rs reads it: the forms and
rules of reads_the_forms_and_their_rules_in_class_side_declarations, its refusals with their words
and positions inside the entry, the classic declaration string of
reads_the_classic_variable_name_string, and #exportDescriber kept as data
(reads_an_export_describer_as_data). Since slice WS-K45 a package.st's text too, readPackage:
against reads_extensions_and_packages and package_header's refusals."
Class {
	#name : #ClassDefinitionReaderTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
ClassDefinitionReaderTest >> read: aString [
	^ ClassDefinitionReader read: aString
]

{ #category : #helpers }
ClassDefinitionReaderTest >> errorOf: aString [
	| error |
	error := [ ClassDefinitionReader read: aString. nil ] on: ParseError do: [ :e | e return: e ].
	self assert: error notNil description: aString , ' read without error'.
	^ error
]

{ #category : #helpers }
ClassDefinitionReaderTest >> assertError: aString mentions: aFragment [
	| error |
	error := self errorOf: aString.
	self assert: (error problem includesSubstring: aFragment) description: aString , ' gave: ' , error problem.
	^ error
]

{ #category : #helpers }
ClassDefinitionReaderTest >> pointHeader [
	^ '"A Point is an immutable pair of ""numbers"" [x. y]."
Class {
	#name : #Point,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #x, #y ],
	#equalityKey : [ #x ],
	#constraints : { #x : #number, #y : #number },
	#category : ''Kernel-Values''
}'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsAValueClassWithEveryHeaderKey [
	| definition |
	definition := self read: self pointHeader.
	self assert: definition name equals: #Point.
	self assert: definition superclassName equals: #ValueObject.
	self assert: definition kind equals: #value.
	self assert: definition type equals: #normal.
	self assert: definition fields equals: #(#x #y) asArray.
	self assert: definition equalityKey equals: #(#x) asArray.
	self assert: definition constraints equals: (Array with: #x -> #number with: #y -> #number).
	self assert: (definition constraintFor: #y) equals: #number.
	self assert: (definition constraintFor: #z) isNil.
	self assert: definition category equals: 'Kernel-Values'.
	self assert: definition comment equals: 'A Point is an immutable pair of "numbers" [x. y].'.
	self assert: definition instanceVariables isEmpty.
	self assert: definition extra isEmpty.
	self assert: definition isValueClass.
	self deny: definition isExtension.
	self assert: definition slotNames equals: #(#x #y) asArray.
	self assert: definition headerKind equals: #class.
	self assert: definition isValue.
	self assert: definition fields isReadOnly.
	self assert: definition printString equals: 'ClassDefinition(Point < ValueObject #value)'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testAnEqualityKeyMayNameInheritedFields [
	"§1.7.1: a header shows the fields its class declares, not the inherited ones. A key that names
	another field is read, for PackageManager to compare with the superclass's fields; a header
	without a key names none; a repeated entry is refused here, and so is an unknown one in a class
	without a superclass (testHeaderErrorsNameLineAndColumn)."
	| definition |
	definition := self read: 'Class { #name : #A, #superclass : #B, #kind : #value, #fields : [ #x ], #equalityKey : [ #tag, #x ] }'.
	self assert: definition fields equals: #(#x) asArray.
	self assert: definition equalityKey equals: #(#tag #x) asArray.
	self assert: definition equalityKey isReadOnly.
	self assert: (self read: 'Class { #name : #A, #superclass : #B, #kind : #value, #fields : [ #x ] }') equalityKey isNil.
	self assert: (self read: 'Class { #name : #A, #superclass : #B, #kind : #value, #fields : [ #x ], #equalityKey : [ ] }') equalityKey equals: #() asArray.
	self assertError: 'Class { #name : #A, #superclass : #B, #kind : #value, #equalityKey : [ #tag, #tag ] }' mentions: '#equalityKey names #tag twice'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsAnIdentityClassWithVariablesAndShape [
	| definition |
	definition := self read: 'Class {
	#name : #Registry,
	#superclass : #Object,
	#type : #variable,
	#instVars : [ ''entries'', ''count'' ],
	#classVars : [ ''Default'' ],
	#classInstVars : [ ''instanceCount'' ],
	#category : ''Kernel-Objects'',
	#package : ''Kernel-Objects'',
	#comment : ''Comment in the header.''
}'.
	self assert: definition kind equals: #identity.
	self assert: definition type equals: #variable.
	self assert: definition instanceVariables equals: #(#entries #count) asArray.
	self assert: definition classVariableNames equals: #(#Default) asArray.
	self assert: definition classVariables first form equals: #constant.
	self assert: definition classVariables first isConstant.
	self assert: definition classInstanceVariableNames equals: #(#instanceCount) asArray.
	self assert: definition comment equals: 'Comment in the header.'.
	self assert: definition fields isEmpty.
	self assert: definition equalityKey isNil.
	self assert: definition slotNames equals: #(#entries #count) asArray.
	self assert: definition extra equals: (Array with: #package -> 'Kernel-Objects').
	self assert: (definition extraAt: #package) equals: 'Kernel-Objects'.
	self assert: (definition extraAt: #missing) isNil.
	"#weak is read since slice WS-W2.1 and #ephemeron since WS-W2.2 (ADR-023 A.6):
	testTheWeakShapesAreReadAndTheSubclassesOfTheWeakClassesRefused."
	#( #(bytes variableByte) #(variableByte variableByte) #(words variableWord) #(variableWord variableWord) #(weak weak) #(ephemeron ephemeron) #(immediate immediate) #(compiledMethod compiledMethod) #(normal normal) #(variable variable) ) do: [ :pair |
		self assert: (self read: 'Class { #name : #A, #superclass : nil, #type : #' , (pair at: 1) asString , ' }') type equals: (pair at: 2) ]
]

{ #category : #tests }
ClassDefinitionReaderTest >> testTheWeakShapesAreReadAndTheSubclassesOfTheWeakClassesRefused [
	"ADR-023 A.6, as tonel.rs's
	the_weak_shapes_are_read_and_the_subclasses_of_the_weak_classes_refused: #weak read since
	slice WS-W2.1 for an identity class without instance variables — refused with them, with
	weakInstanceVariablesMessage's text, and for a value class —; #ephemeron read since WS-W2.2
	for an identity class, its instance variables the key and the value part, and refused for a
	value class with the older text; a subclass of WeakArray or Ephemeron, whatever its shape,
	with the text every reader gives; each error the header's. The two classes themselves and
	subclasses of the shells read."
	| weak ephemeron named |
	weak := self read: 'Class { #name : #A, #superclass : #ArrayedCollection, #type : #weak }'.
	self assert: weak kind equals: #identity.
	self assert: weak type equals: #weak.
	ephemeron := self read: 'Class { #name : #E, #superclass : #IdentityObject, #type : #ephemeron, #instVars : [ ''key'', ''value'' ] }'.
	self assert: ephemeron kind equals: #identity.
	self assert: ephemeron type equals: #ephemeron.
	self assert: ephemeron instanceVariables equals: #(#key #value) asArray.
	named := self errorOf: 'Class { #name : #A, #superclass : #IdentityObject, #type : #weak, #instVars : [ ''strong'' ] }'.
	self assert: named problem equals: ClassDefinitionReader weakInstanceVariablesMessage.
	self assert: (Array with: named line with: named column) equals: #(1 7) asArray.
	self assert: ClassDefinitionReader weakInstanceVariablesMessage
		equals: '#type #weak takes no named instance variable, its own or inherited: every slot of a weak object is weak; keep strong state in a class that holds a WeakArray in an instance variable, as WeakIdentitySet does'.
	self assertError: 'Class { #name : #A, #superclass : #ValueObject, #kind : #value, #type : #weak }'
		mentions: 'a value class cannot have the #type weak'.
	self assertError: 'Class { #name : #A, #superclass : #ValueObject, #kind : #value, #type : #ephemeron }'
		mentions: 'a value class cannot have the #type ephemeron'.
	#(#WeakArray #Ephemeron #UndefinedObject #True #False) do: [ :superclass |
		#('' ', #type : #variable' ', #instVars : [ ''extra'' ]') do: [ :rest |
			| error |
			error := self errorOf: 'Class { #name : #Mine, #superclass : #' , superclass , rest , ' }'.
			self assert: error problem equals: (ClassDefinitionReader unsubclassableMessageFor: superclass).
			self assert: error line equals: 1 ] ].
	self assert: (ClassDefinitionReader unsubclassableMessageFor: #WeakArray)
		equals: 'WeakArray takes no subclass: the elements of a subclass would not be weak; keep a WeakArray in an instance variable, as WeakIdentitySet does'.
	self assert: ((ClassDefinitionReader unsubclassableMessageFor: #Ephemeron) includesSubstring: 'a subclass would hold its key strongly').
	"D190 (4), slice WS-K93: nil's, true's and false's classes take no subclass, with the Tonel
	reader's text (tonel::unsubclassable_message), which says why."
	self assert: (ClassDefinitionReader unsubclassableMessageFor: #True)
		equals: 'True takes no subclass: nil, true and false are the one instance of their class each, by definition; a subclass''s instance would inherit isNil or ifTrue: answering as nil or a Boolean, while every inlined site and the identity test take it for another object; a class that wants their protocol copies it into a hierarchy of its own'.
	#( #(MyWeakSet WeakIdentitySet) #(MyWeakTable WeakIdentityKeyDictionary) #(WeakArray ArrayedCollection) #(Ephemeron IdentityObject) #(MyBoolean Boolean) #(True Boolean) #(UndefinedObject ValueObject) ) do: [ :pair |
		self assert: (self read: 'Class { #name : #' , (pair at: 1) , ', #superclass : #' , (pair at: 2) , ' }') superclassName equals: (pair at: 2).
		self assert: (ClassDefinitionReader unsubclassableMessageFor: (pair at: 2)) isNil ].
	self assert: (ClassDefinitionReader unsubclassableMessageFor: nil) isNil
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsRootAbstractAndExceptionClasses [
	| root bytes abstract exception schema report projection bare |
	root := self read: 'Class { #name : #Object, #superclass : nil }'.
	self assert: root superclassName isNil.
	self assert: root kind equals: #identity.
	bytes := self read: 'Class { #name : #ByteArray, #superclass : #ValueSequence, #kind : #value, #domain : #bytes, #type : #variableByte }'.
	self assert: (Array with: bytes kind with: bytes type with: bytes domain) equals: #(#value #variableByte #bytes) asArray.
	self assert: bytes fields isEmpty.
	self assert: bytes extra isEmpty.
	self assertError: 'Class { #name : #A, #superclass : nil, #domain : #numeric }' mentions: '#domain is only allowed with #kind'.
	abstract := self read: 'Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract, #fields : [ #tag ] }'.
	self assert: abstract kind equals: #abstract.
	self assert: abstract isValueClass.
	self assert: abstract fields equals: #(#tag) asArray.
	self assert: abstract equalityKey isNil.
	exception := self read: 'Class {
	#name : #ValidationFailure,
	#superclass : #Error,
	#instVars : [ ''code'', ''fieldName'', ''workingObject'' ],
	#escapeSchema : {
		#tag : #ValidationFailure,
		#delivery : #typed,
		#fields : { #code : #completedValue, #fieldName : #immutableText },
		#omitting : { #workingObject : nil },
		#causalLimit : 16,
		#resumption : #scalar,
		#summary : { #code : #typeTag },
		#note : ''kept''
	}
}'.
	schema := exception escapeSchema.
	self assert: schema tag equals: #ValidationFailure.
	self assert: schema delivery equals: #typed.
	self assert: schema fields equals: (Array with: #code -> #completedValue with: #fieldName -> #immutableText).
	self assert: schema fieldNames equals: #(#code #fieldName) asArray.
	self assert: (schema kindOf: #code) equals: #completedValue.
	self assert: schema omitting equals: (Array with: #workingObject -> nil).
	self assert: schema causalLimit equals: 16.
	self assert: schema resumption equals: #scalar.
	self assert: schema summary equals: (Array with: #code -> #typeTag).
	self assert: schema extra equals: (Array with: #note -> 'kept').
	self assert: exception exportProjection isNil.
	self assert: schema isValue.
	report := self read: 'Class {
	#name : #ParseReport,
	#superclass : #Object,
	#instVars : [ ''source'', ''errors'', ''tree'', ''scratch'' ],
	#exportProjection : { #fields : { #source : #immutableText, #errors : #projection, #tree : #projection }, #limits : { #depth : 32, #nodes : 20000, #bytes : 1048576 } },
	#category : ''Compiler-Diagnostics''
}'.
	projection := report exportProjection.
	self assert: projection fields equals: (Array with: #source -> #immutableText with: #errors -> #projection with: #tree -> #projection).
	self assert: projection limits equals: (Array with: #depth -> 32 with: #nodes -> 20000 with: #bytes -> 1048576).
	self assert: projection extra isEmpty.
	self assert: report extra isEmpty.
	self assert: projection isValue.
	bare := (self read: 'Class { #name : #P, #superclass : nil, #exportProjection : { #fields : { }, #sealed : true } }') exportProjection.
	self assert: bare fields isEmpty.
	self assert: bare limits isEmpty.
	self assert: bare extra equals: (Array with: #sealed -> true)
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsVarMarkersInClassSideDeclarations [
	| definition |
	definition := self read: 'Class {
	#name : #Fixture,
	#superclass : #Object,
	#classVars : [ ''Count'', ''var Armed'', #Plain, #''var  Quoted'', ''var'' ],
	#classInstVars : [ ''var cache'', ''limit'' ]
}'.
	self assert: definition classVariableNames equals: #(#Count #Armed #Plain #Quoted #var) asArray.
	self assert: definition classInstanceVariableNames equals: #(#cache #limit) asArray.
	self assert: (definition classVariables collect: [ :each | each form ]) equals: #(#constant #var #constant #var #constant) asArray.
	self assert: (definition classInstanceVariables collect: [ :each | each form ]) equals: #(#var #constant) asArray.
	self assert: (definition classVariables collect: [ :each | each printString ]) equals: #('Count' 'var Armed' 'Plain' 'var Quoted' 'var') asArray.
	self assert: (definition declaresVar: #Armed).
	self assert: (definition declaresVar: #cache).
	self deny: (definition declaresVar: #Count).
	self deny: (definition declaresVar: #limit).
	self assert: definition classVariables first isValue.
	"tonel.rs reads_var_markers_in_class_side_declarations: the problem inside the entry, then the
	entry and the rule, with the Rust reader's words."
	#(#('''a b''' 'declares more than one variable (a and b)') #('''var a b''' 'declares more than one variable (a and b)')
		#('''1x''' '"1x" is not a variable name') #('''self''' '"self" is not a variable name') #('''''' 'the entry is empty')) do: [ :pair |
			| error |
			error := self assertError: 'Class { #name : #A, #superclass : nil, #classVars : [ ' , pair first , ' ] }' mentions: pair last.
			self assert: (error problem includesSubstring: 'must be a variable name') description: error problem.
			self assert: (error problem includesSubstring: 'optionally with a form') description: error problem ].
	self assertError: 'Class { #name : #A, #superclass : nil, #classVars : [ ''X'', ''var X'' ] }' mentions: '#classVars names #X twice'.
	self assertError: 'Class { #name : #A, #superclass : nil, #instVars : [ ''var x'' ] }' mentions: 'an instance variable is always mutable'.
	self assertError: 'Class { #name : #A, #superclass : nil, #classVars : 3 }' mentions: '#classVars must be an array'.
	self assertError: 'Class { #name : #A, #superclass : nil, #classInstVars : [ 3 ] }' mentions: '#classInstVars must contain symbols or strings'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsTheFormMarkersAndTheirRules [
	"tonel.rs reads_the_forms_and_their_rules_in_class_side_declarations (ADR-021 F.1, D37 question
	4; slice WS-B6.3): the form word before the name, an optional := rule after it — a block, a
	literal or a parenthesised expression, its text as written, brackets inside strings, comments
	and literal arrays nesting as in a method body —, in both lists."
	| definition |
	definition := self read: 'Class {
	#name : #Fixture,
	#superclass : #IdentityObject,
	#classVars : [
		''local Cache := [ Dictionary new ]'',
		''dynamic Current := nil'',
		''once Default := [ self new ]'',
		''local Count'',
		''once Settings'',
		''local Zero := 0'',
		''dynamic Mode := #strict'',
		''local Table := (Dictionary new: 4)'',
		''local Negative := -1'',
		''local Shape := #(1 $] ''''x'''' (2 3))'',
		''local Bytes := #[1 2 3]'',
		''local Text := ''''a ] b'''''',
		''once Sizes := [ { #[1 2] size. [ #[3] ] value } ]'',
		#''once  Lazy := [ "a ] comment" self name ]'' ],
	#classInstVars : [ ''local tally := [ 0 ]'', ''dynamic mode'', ''var hits'', ''origin'' ]
}'.
	self assert: definition classVariableNames equals: #(#Cache #Current #Default #Count #Settings #Zero #Mode #Table #Negative #Shape #Bytes #Text #Sizes #Lazy) asArray.
	self assert: definition classInstanceVariableNames equals: #(#tally #mode #hits #origin) asArray.
	self assert: (definition classVariables collect: [ :each | each form ]) equals: #(#local #dynamic #once #local #once #local #dynamic #local #local #local #local #local #once #once) asArray.
	self assert: (definition classVariables collect: [ :each | each rule ])
		equals: #('[ Dictionary new ]' 'nil' '[ self new ]' nil nil '0' '#strict' '(Dictionary new: 4)' '-1' '#(1 $] ''x'' (2 3))' '#[1 2 3]' '''a ] b''' '[ { #[1 2] size. [ #[3] ] value } ]' '[ "a ] comment" self name ]') asArray.
	self assert: (definition classInstanceVariables collect: [ :each | each form ]) equals: #(#local #dynamic #var #constant) asArray.
	self assert: (definition classInstanceVariables collect: [ :each | each rule ]) equals: #('[ 0 ]' nil nil nil) asArray.
	self assert: definition classVariables first printString equals: 'local Cache := [ Dictionary new ]'.
	self assert: (definition formOf: #tally) equals: #local.
	self assert: (definition formOf: #origin) equals: #constant.
	self assert: (definition formOf: #Missing) isNil.
	self deny: (definition declaresVar: #Cache).
	self assert: (definition declaresVar: #hits).
	self assert: definition classSideForms first equals: #(#Cache #local) asArray.
	self assert: (definition classSideForms collect: [ :each | each first ]) equals: #(#Cache #Current #Default #Count #Settings #Zero #Mode #Table #Negative #Shape #Bytes #Text #Sizes #Lazy #tally #mode #hits) asArray
]

{ #category : #tests }
ClassDefinitionReaderTest >> testRefusesWhatTheFormsCannotRead [
	"tonel.rs reads_the_forms_and_their_rules_in_class_side_declarations' refusals (ADR-021 F.1;
	slice WS-B7.1's conservative decisions 1 to 4): each with the Rust reader's words and its
	position inside the entry."
	| source var error |
	#(#('''Cache := [ 1 ]''' 'a rule needs a form')
		#('''var Hits := 0''' 'a `var` variable takes no rule')
		#('''dynamic Current := [ nil ]''' 'is its default value, not a block')
		#('''once Default := 3''' 'must be a block, evaluated in the reading process')
		#('''local Cache := Transcript''' 'parenthesised expression, found "Transcript"')
		#('''local Cache := Transcript foo''' 'write `(Transcript foo)`')
		#('''local Cache := [ 1''' 'is not closed')
		#('''local Cache := ( 1''' 'is not closed')
		#('''local Cache := #(1 2''' 'is not closed')
		#('''local Cache := [ 1 ] extra''' 'declares more than one variable (Cache and extra)')
		#('''local Cache := 1 2''' '"2" is not a variable name')
		#('''local Cache := ^ 1''' 'must be a block, a literal or a parenthesised expression')
		#('''local Cache := ( 1. 2 )''' 'malformed rule of Cache')
		#('''local Cache := ''''unterminated''' 'malformed declaration')
		#('''local Cache :=''' 'a rule is expected after `Cache :=`')
		#('''local nil := 1''' '"nil" is not a variable name') ) do: [ :pair |
			error := self assertError: 'Class { #name : #A, #superclass : nil, #classVars : [ ' , pair first , ' ] }' mentions: pair last.
			self assert: (error problem includesSubstring: 'must be a variable name, optionally with a form') description: error problem ].
	"The position points at the problem inside the entry: the rule of Cache here."
	source := 'Class {
	#name : #A,
	#superclass : nil,
	#classVars : [ ''Cache := [ 1 ]'' ]
}'.
	error := self errorOf: source.
	self assert: error line equals: 4.
	self assert: error column equals: 27.
	self assert: error problem
		equals: '#classVars entry "Cache := [ 1 ]" must be a variable name, optionally with a form (`var`, `local`, `dynamic`, `once`) before it and `:= rule` after it: a rule needs a form: declare `local Cache := ...`, `dynamic Cache := ...` or `once Cache := ...`'.
	"A quoted symbol: the position inside its quotes, at the second name."
	error := self errorOf: 'Class { #name : #A, #superclass : nil, #classVars : [ #''var a b'' ] }'.
	self assert: error column equals: 63.
	self assertError: 'Class { #name : #A, #superclass : nil, #instVars : [ ''local x'' ] }' mentions: 'an instance variable is always mutable and takes no rule'.
	self assertError: 'Class { #name : #A, #superclass : nil, #classVars : [ ''local X := [ 1 ]'', ''once X := [ 2 ]'' ] }' mentions: '#classVars names #X twice'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsTheClassicDeclarationString [
	"tonel.rs reads_the_classic_variable_name_string: the grammar over a whitespace-separated
	declaration text (declarationsIn:, scan_declarations) — a form word followed by a name marks
	it, a form word at the end is a name — and one entry (declarationOfEntry:,
	parse_class_side_entry) with the byte offsets of its name and rule."
	| summary var entry |
	summary := [ :text | (ClassDefinitionReader declarationsIn: text) collect: [ :each | each first printString ] ].
	self assert: (summary value: 'Count var Armed') equals: #('Count' 'var Armed') asArray.
	self assert: (summary value: '  var a
	var  b c var') equals: #('var a' 'var b' 'c' 'var') asArray.
	self assert: (summary value: 'var var') equals: #('var var') asArray.
	self assert: (summary value: 'local once') equals: #('local once') asArray.
	self
		assert: (summary value: 'Count local Cache := [ Dictionary new ] var Armed dynamic Current := nil once Default := [ self new ] local Zero := 0')
		equals: #('Count' 'local Cache := [ Dictionary new ]' 'var Armed' 'dynamic Current := nil' 'once Default := [ self new ]' 'local Zero := 0') asArray.
	self assert: (summary value: '') isEmpty.
	self should: [ ClassDefinitionReader declarationsIn: 'a 2b' ] raise: ParseError.
	self assert: ([ ClassDefinitionReader declarationsIn: 'a 2b' ] on: ParseError do: [ :e | e return: e problem ]) equals: '"2b" is not a variable name'.
	self should: [ ClassDefinitionReader declarationsIn: 'var nil' ] raise: ParseError.
	self assert: (([ ClassDefinitionReader declarationsIn: 'local Cache := Transcript foo' ] on: ParseError do: [ :e | e return: e problem ]) includesSubstring: 'write `(Transcript foo)`').
	self assert: (([ ClassDefinitionReader declarationsIn: 'Cache := [ 1 ]' ] on: ParseError do: [ :e | e return: e problem ]) includesSubstring: 'a rule needs a form').
	entry := (ClassDefinitionReader declarationsIn: ' var  x ') first.
	self assert: entry first printString equals: 'var x'.
	self assert: (entry at: 2) equals: 6.
	self assert: (entry at: 3) isNil.
	entry := (ClassDefinitionReader declarationsIn: 'local x := [ 1 ]') first.
	self assert: (entry at: 3) equals: 11.
	self assert: entry first rule equals: '[ 1 ]'.
	self assert: (ClassDefinitionReader declarationOfEntry: 'x') form equals: #constant.
	self should: [ ClassDefinitionReader declarationOfEntry: 'var x y' ] raise: ParseError.
	self assert: (ClassDefinitionReader declarationOfEntry: 'über') name equals: #über.
	self assert: ([ ClassDefinitionReader declarationOfEntry: '' ] on: ParseError do: [ :e | e return: e problem ]) equals: 'the entry is empty'.
	self assert: (ClassDefinitionReader debugStringOf: 'a "b"	\c
') equals: '"a \"b\"\t\\c\n"'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsAnExportDescriberAsData [
	"tonel.rs reads_an_export_describer_as_data (ADR-016 §4, ADR-021 A.2): the describer's selector
	is read and kept as data, never run — in extra here, answered by exportDescriber —, and a value
	that is not a name is refused."
	| described |
	described := self read: 'Class { #name : #D, #superclass : nil, #instVars : [ ''a'' ], #exportDescriber : #describeForExport }'.
	self assert: described exportDescriber equals: #describeForExport.
	self assert: (described extraAt: #exportDescriber) equals: #describeForExport.
	self assert: (self read: 'Class { #name : #P, #superclass : nil }') exportDescriber isNil.
	self assertError: 'Class { #name : #D, #superclass : nil, #exportDescriber : 3 }' mentions: '#exportDescriber must be a symbol or string'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsAnExtensionHeader [
	| definition |
	definition := self read: 'Extension { #name : #Object }'.
	self assert: definition isExtension.
	self assert: definition name equals: #Object.
	self assert: definition superclassName isNil.
	self assert: definition instanceVariables isEmpty.
	self assert: definition printString equals: 'ClassDefinition(Object extension)'.
	self assertError: 'Extension { #name : #O, #category : #x }' mentions: 'unknown header key #category'.
	self assertError: 'Extension { }' mentions: 'missing header key #name'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsHeadersOnly [
	| definition |
	definition := self read: '  "c" Class { #name : #A, #superclass : nil } "a trailing comment"  '.
	self assert: definition name equals: #A.
	self assert: definition comment equals: 'c'.
	self assertError: 'Class { #name : #A, #superclass : nil }
A >> foo [ ^ 1 ]' mentions: 'only the header belongs here'.
	self assertError: 'Package { #name : #P }' mentions: '''Class'' or ''Extension'' expected, found "Package"'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsAPackageStAsTheRustReaderDoes [
	"readPackage: (slice WS-K45), tonel.rs's reads_extensions_and_packages and the policy tests: the leading comment, the requirements, the policies' default and #classic, #globals and an uninterpreted key kept as data; then package_header's refusals with its messages, and nothing after the header."
	| var record var error |
	record := ClassDefinitionReader readPackage: '"Values of the kernel; ""quoted"" once."
Package { #name : #''Kernel-Values'', #requires : [ #''Kernel-Objects'', ''Kernel-Numbers'' ], #globals : [ #Transcript ], #author : ''ts'' }
'.
	self assert: record isReadOnly.
	self assert: (record at: 1) equals: #'Kernel-Values'.
	self assert: (record at: 2) equals: #(#'Kernel-Objects' #'Kernel-Numbers') asArray.
	self assert: (record at: 2) isReadOnly.
	self assert: (record at: 3) equals: 'Values of the kernel; "quoted" once.'.
	self assert: (record at: 4) equals: #immutable.
	self assert: (record at: 5) equals: #immutable.
	self assert: ((record at: 6) collect: [ :each | each key ]) asArray equals: #(#globals #author) asArray.
	record := ClassDefinitionReader readPackage: 'Package { #name : #P, #temporaries : #classic, #classVariables : ''classic'', #comment : ''c'' } "a trailing comment"'.
	self assert: (record at: 2) equals: #() asArray.
	self assert: (record at: 3) equals: 'c'.
	self assert: (record at: 4) equals: #classic.
	self assert: (record at: 5) equals: #classic.
	self assert: (record at: 6) isEmpty.
	self assert: ((ClassDefinitionReader readPackage: 'Package { #name : #P, #requires : nil }') at: 3) isNil.
	#(
		#('Package { #requires : [ ] }' 'missing header key #name')
		#('Package { #name : #P, #requires : [ #P ] }' 'package P requires itself')
		#('Package { #name : #P, #requires : #Q }' '#requires must be an array of names, found a symbol')
		#('Package { #name : #P, #requires : [ 1 ] }' '#requires must contain symbols or strings, found an integer')
		#('Package { #name : #P, #temporaries : #mutable }' '#temporaries must be #immutable or #classic, found #mutable')
		#('Package { #name : #P, #classVariables : #sealed }' '#classVariables must be #immutable or #classic, found #sealed')
		#('Package { #name : #P, #globals : 3 }' '#globals must be an array of names, found an integer')
		#('"c" Package { #name : #P, #comment : ''d'' }' 'the comment is given both before the header and as #comment')
		#('Package { #name : #P, #name : #Q }' 'header key #name is given twice')
		#('Package { #name : #P } Package { #name : #Q }' 'unexpected text after the package header')
		#('Class { #name : #P, #superclass : nil }' '''Package'' expected, found "Class"')
		#('Package { #name : #P' '''}'' in STON dictionary expected')) do: [ :pair |
			error := [ ClassDefinitionReader readPackage: pair first. nil ] on: ParseError do: [ :e | e return: e ].
			self assert: error notNil description: pair first , ' read without error'.
			self assert: (error problem includesSubstring: pair last) description: pair first , ' gave: ' , error problem ]
]

{ #category : #tests }
ClassDefinitionReaderTest >> testKeepsTheStonSubsetAsData [
	| definition datum |
	definition := self read: 'Class { #name : #A, #superclass : nil, #a : [ 1, -2, ''it''''s'', #''q s'', #at:put:, nil, true, false, [ ], { } ], ''b'' : #c }'.
	datum := definition extraAt: #a.
	self assert: datum isReadOnly.
	self assert: datum equals: { 1. -2. 'it''s'. #'q s'. #at:put:. nil. true. false. #() asArray. #() asArray }.
	self assert: (definition extraAt: #b) equals: #c.
	self assert: (definition extra collect: [ :each | each key ]) equals: #(#a #b) asArray.
	#('Class { #a : }' 'Class { #a }' 'Class { 1 : 2 }' 'Class { #a : [ 1 2 ] }' 'Class { #a : foo }' 'Class { #a : # }' 'Class { #a : 99999999999999999999 }' 'Class { #a : ''unterminated }' 'Class { #a : #''unterminated }' 'Class { #a : [ 1, ' 'Class { #a : 1' 'Class { #a : @ }' 'Class' 'Class 5' '') do: [ :bad |
		self errorOf: bad ].
	self assertError: 'Class { #a : foo }' mentions: 'STON value expected, found the word "foo" (symbols are written #foo)'.
	self assertError: 'Class { 1 : 2 }' mentions: 'dictionary keys must be symbols or strings'.
	self assertError: 'Class { #a : [ 1 2 ] }' mentions: ''','' or '']'' in STON array expected'.
	self assertError: 'Class { #a : 99999999999999999999 }' mentions: 'invalid STON integer'.
	self assertError: 'Class' mentions: '''{'' expected'.
	self assertError: 'Class 5' mentions: '''{'' expected, found "5"'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testHeaderErrorsNameLineAndColumn [
	| cases error |
	cases := #(
		#('Class { #superclass : nil }' 'missing header key #name')
		#('Class { #name : #A }' 'missing header key #superclass')
		#('Class { #name : 1, #superclass : nil }' '#name must be a symbol or string')
		#('Class { #name : #A, #superclass : nil, #kind : #weird }' '#kind must be')
		#('Class { #name : #A, #superclass : nil, #type : #odd }' 'unknown instance #type')
		#('Class { #name : #A, #superclass : nil, #fields : [ #x ] }' 'only allowed with #kind')
		#('Class { #name : #A, #superclass : nil, #kind : #value, #instVars : [ ''x'' ] }' 'declares #fields, not #instVars')
		#('Class { #name : #A, #superclass : nil, #kind : #value, #type : #weak }' 'a value class cannot have the #type weak')
		#('Class { #name : #A, #superclass : nil, #kind : #value, #fields : [ #x, #x ] }' '#fields names #x twice')
		#('Class { #name : #A, #superclass : nil, #kind : #value, #fields : [ #x ], #equalityKey : [ #y ] }' '#equalityKey entry #y is not a declared field')
		#('Class { #name : #A, #superclass : nil, #kind : #value, #fields : [ #x ], #equalityKey : [ #x, #x ] }' '#equalityKey names #x twice')
		#('Class { #name : #A, #superclass : nil, #kind : #value, #fields : [ #x ], #constraints : { #y : #number } }' '#constraints entry #y is not a declared field')
		#('Class { #name : #A, #superclass : nil, #kind : #value, #fields : [ #x ], #constraints : { #x : 1 } }' '#constraints values must be symbols')
		#('Class { #name : #A, #superclass : nil, #instVars : [ ''a'', ''a'' ] }' '#instVars names #a twice')
		#('Class { #name : #A, #superclass : nil, #instVars : ''a'' }' '#instVars must be an array of names')
		#('Class { #name : #A, #superclass : nil, #instVars : [ 1 ] }' '#instVars must contain symbols or strings')
		#('Class { #name : #A, #superclass : nil, #name : #B }' 'header key #name is given twice')
		#('"c" Class { #name : #A, #superclass : nil, #comment : ''c'' }' 'given both before the header and as #comment')
		#('Class { #name : #A, #superclass : nil, #escapeSchema : { #delivery : #typed } }' 'missing header key #tag')
		#('Class { #name : #A, #superclass : nil, #escapeSchema : { #tag : #T, #causalLimit : -1 } }' '#causalLimit must be a non-negative integer')
		#('Class { #name : #A, #superclass : nil, #escapeSchema : 5 }' '#escapeSchema must be a dictionary')
		#('Class { #name : #A, #superclass : nil, #escapeSchema : { #tag : #T, #causalLimit : #x } }' '#causalLimit must be an integer')
		#('Class { #name : #A, #superclass : nil, #exportProjection : 3 }' '#exportProjection must be a dictionary')
		#('Class { #name : #A, #superclass : nil, #exportProjection : { #limits : { } } }' 'missing #fields in #exportProjection')
		#('Class { #name : #A, #superclass : nil, #exportProjection : { #fields : { #a : 3 } } }' '#fields values must be symbols')
		#('Class { #name : #A, #superclass : nil, #exportProjection : { #fields : { }, #limits : { #depth : #deep } } }' '#limits values must be integers')
		#('Class { #name : #A, #superclass : nil, #exportProjection : { #fields : { }, #limits : [ 1 ] } }' '#limits must be a dictionary') ).
	cases do: [ :pair |
		| e |
		e := self assertError: (pair at: 1) mentions: (pair at: 2).
		self assert: e line equals: 1.
		self assert: e column >= 1.
		self assert: e isSyntax ].
	error := self errorOf: (String withAll: { Character lf. Character lf }) , '  Trait { #name : #T }'.
	self assert: (Array with: error line with: error column) equals: #(3 3) asArray.
	self assert: error problem equals: '''Class'' or ''Extension'' expected, found "Trait"'.
	self assert: error messageText equals: '3:3: ''Class'' or ''Extension'' expected, found "Trait"'.
	self assertError: '"unterminated comment' mentions: 'unterminated comment'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testTwoHeadersSayTheSameHoweverTheyAreWritten [
	"saysTheSameAs: looks at what a header defines: its keys in another order, a default written out or left out, the category as a Symbol, other spaces. Each thing that it defines counts."
	| says |
	says := [ :one :other | (ClassDefinitionReader read: one) saysTheSameAs: (ClassDefinitionReader read: other) ].
	self assert: (says value: '"A point."
Class {
	#name : #HeaderProbe,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #x, #y ],
	#constraints : { #x : #number },
	#category : ''Shapes''
}' value: '"A point."
Class { #category : #Shapes, #constraints : { #x : #number }, #fields : [ #x, #y ], #kind : #value, #superclass : #ValueObject, #name : #HeaderProbe }').
	self assert: (says value: 'Class { #name : #HeaderProbe, #superclass : #Object, #instVars : [ ''a'' ], #classVars : [ ''B'' ] }' value: 'Class { #name : #HeaderProbe, #superclass : #Object, #kind : #identity, #classVars : [ ''B'' ], #instVars : [ ''a'' ] }').
	#('Class { #name : #HeaderProbe, #superclass : #Object, #instVars : [ ''b'' ] }'
		'Class { #name : #HeaderProbe, #superclass : #Object, #instVars : [ ''a'', ''b'' ] }'
		'Class { #name : #HeaderProbe, #superclass : #Model, #instVars : [ ''a'' ] }'
		'Class { #name : #HeaderProbe, #superclass : #Object, #instVars : [ ''a'' ], #type : #variable }'
		'Class { #name : #HeaderProbe, #superclass : #Object, #instVars : [ ''a'' ], #category : ''Shapes'' }'
		'Class { #name : #HeaderProbe, #superclass : #Object, #instVars : [ ''a'' ], #classInstVars : [ ''c'' ] }'
		'"Said." Class { #name : #HeaderProbe, #superclass : #Object, #instVars : [ ''a'' ] }') do: [ :each |
			self deny: (says value: 'Class { #name : #HeaderProbe, #superclass : #Object, #instVars : [ ''a'' ] }' value: each) description: each ]
]

{ #category : #tests }
ClassDefinitionReaderTest >> testTheOrderOfPairsSaysNothing [
	"saysTheSameAs: takes the pairs of #constraints, #escapeSchema, #exportProjection and of keys that the reader doesn't interpret in any order, and the elements of a list in theirs. Each pair counts."
	| says |
	says := [ :one :other |
		[ :read | (read value: one) saysTheSameAs: (read value: other) ] value: [ :keys | ClassDefinitionReader read: 'Class { #name : #HeaderProbe, #superclass : #ValueObject, #kind : #value, #fields : [ #x, #y ], ', keys, ' }' ] ].
	self pairs: #('#constraints : { #x : #number, #y : #text }' '#constraints : { #y : #text, #x : #number }'
		'#escapeSchema : { #tag : #T, #delivery : #typed, #fields : { #x : #immutableText, #y : #projection } }' '#escapeSchema : { #fields : { #y : #projection, #x : #immutableText }, #delivery : #typed, #tag : #T }'
		'#exportProjection : { #fields : { #x : #immutableText }, #limits : { #depth : 3, #nodes : 20 } }' '#exportProjection : { #limits : { #nodes : 20, #depth : 3 }, #fields : { #x : #immutableText } }'
		'#one : { #a : 1, #b : [ 1, 2 ] }, #two : ''x''' '#two : ''x'', #one : { #b : [ 1, 2 ], #a : 1 }') do: [ :one :other |
			self assert: (says value: one value: other) description: one.
			self assert: (says value: one value: one) description: one ].
	self pairs: #('#constraints : { #x : #number, #y : #text }' '#constraints : { #x : #text, #y : #number }'
		'#constraints : { #x : #number }' '#constraints : { #x : #number, #y : #text }'
		'#escapeSchema : { #tag : #T, #delivery : #typed, #fields : { #x : #immutableText } }' '#escapeSchema : { #tag : #T, #delivery : #typed, #fields : { #x : #projection } }'
		'#escapeSchema : { #tag : #T, #delivery : #typed }' '#category : ''Shapes'''
		'#exportProjection : { #fields : { #x : #immutableText }, #limits : { #depth : 3 } }' '#exportProjection : { #fields : { #x : #immutableText }, #limits : { #depth : 4 } }'
		'#one : { #b : [ 1, 2 ] }' '#one : { #b : [ 2, 1 ] }'
		'#one : 1' '#other : 1') do: [ :one :other |
			self deny: (says value: one value: other) description: one.
			self deny: (says value: other value: one) description: other ]
]

{ #category : #support }
ClassDefinitionReaderTest >> pairs: anArray do: aBlock [
	1 to: anArray size by: 2 do: [ :at | aBlock value: (anArray at: at) value: (anArray at: at + 1) ]
]

{ #category : #'tests - headers' }
ClassDefinitionReaderTest >> testAHeaderGetsAnotherPackage [
	"Only the value of #package is another one; where there is none the pair comes after the last. The comment and every other character stay. A text that doesn't read is an error."
	#(('Class { #name : #A, #superclass : nil, #package : #Old, #x : { #package : ''In'' } }' 'Class { #name : #A, #superclass : nil, #package : ''New'', #x : { #package : ''In'' } }')
		('"ü, {" Class{''package'':''Old'',#name :#A,#superclass :nil}' '"ü, {" Class{''package'':''New'',#name :#A,#superclass :nil}')
		('Class { #name : #A, #superclass : nil }' 'Class { #name : #A, #superclass : nil, #package : ''New'' }')) do: [ :pair |
		self assert: (pair at: 2) equals: (ClassDefinitionReader header: (pair at: 1) inPackage: #New) ].
	self should: [ ClassDefinitionReader header: 'Class { #name' inPackage: #New ] raise: ParseError
]

{ #category : #'tests - headers' }
ClassDefinitionReaderTest >> testTheCategoryOfAMethodsDictionary [
	#(('{ #category : #x }' #x) ('{''category'':''a b''}' #'a b') ('{ #note : ''#category : #y'', #category : #x }' #x) ('{ #more : { #category : #x } }' nil) ('{ }' nil) ('{ #category : nil }' nil)) do: [ :pair |
		self assert: (pair at: 2) equals: (ClassDefinitionReader categoryIn: (pair at: 1)) ].
	#('{#category:#x}' '{ #category : 5 }' '{ #category : #x, #category : #y }' '{ #category : #x') do: [ :text |
		self should: [ ClassDefinitionReader categoryIn: text ] raise: ParseError ]
]
