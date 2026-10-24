"ClassDefinitionReader against the header tests of mt_syntax::tonel (ADR-021 B.1, B.6; slice
WS-B6.1): a value class with every header key, an identity class with its variables and shape (and
every shape word), the root, an abstract value class, an exception class with its escape schema and
a class with an export projection, the var markers of the class-side declarations and the form
markers of ADR-021 F.1 with their rules, an extension header, the uninterpreted keys kept as data,
the STON subset, and every header error with the Rust reader's message, its line and column — plus
the rule the reader adds: headers only, never a file with methods."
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
	self assert: definition fields equals: #(#x #y).
	self assert: definition equalityKey equals: #(#x).
	self assert: definition constraints equals: (Array with: #x -> #number with: #y -> #number).
	self assert: (definition constraintFor: #y) equals: #number.
	self assert: (definition constraintFor: #z) isNil.
	self assert: definition category equals: 'Kernel-Values'.
	self assert: definition comment equals: 'A Point is an immutable pair of "numbers" [x. y].'.
	self assert: definition instanceVariables isEmpty.
	self assert: definition extra isEmpty.
	self assert: definition isValueClass.
	self deny: definition isExtension.
	self assert: definition slotNames equals: #(#x #y).
	self assert: definition headerKind equals: #class.
	self assert: definition isValue.
	self assert: definition fields isReadOnly.
	self assert: definition printString equals: 'ClassDefinition(Point < ValueObject #value)'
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
	self assert: definition instanceVariables equals: #(#entries #count).
	self assert: definition classVariableNames equals: #(#Default).
	self assert: definition classVariables first form equals: #constant.
	self assert: definition classVariables first isConstant.
	self assert: definition classInstanceVariableNames equals: #(#instanceCount).
	self assert: definition comment equals: 'Comment in the header.'.
	self assert: definition fields isEmpty.
	self assert: definition equalityKey isEmpty.
	self assert: definition slotNames equals: #(#entries #count).
	self assert: definition extra equals: (Array with: #package -> 'Kernel-Objects').
	self assert: (definition extraAt: #package) equals: 'Kernel-Objects'.
	self assert: (definition extraAt: #missing) isNil.
	#( #(bytes variableByte) #(variableByte variableByte) #(words variableWord) #(variableWord variableWord) #(weak weak) #(immediate immediate) #(ephemeron ephemeron) #(compiledMethod compiledMethod) #(normal normal) #(variable variable) ) do: [ :pair |
		self assert: (self read: 'Class { #name : #A, #superclass : nil, #type : #' , (pair at: 1) asString , ' }') type equals: (pair at: 2) ]
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsRootAbstractAndExceptionClasses [
	| root bytes abstract exception schema report projection bare |
	root := self read: 'Class { #name : #Object, #superclass : nil }'.
	self assert: root superclassName isNil.
	self assert: root kind equals: #identity.
	bytes := self read: 'Class { #name : #ByteArray, #superclass : #ValueSequence, #kind : #value, #domain : #bytes, #type : #variableByte }'.
	self assert: (Array with: bytes kind with: bytes type with: bytes domain) equals: #(#value #variableByte #bytes).
	self assert: bytes fields isEmpty.
	self assert: bytes extra isEmpty.
	self assertError: 'Class { #name : #A, #superclass : nil, #domain : #numeric }' mentions: '#domain is only allowed with #kind'.
	abstract := self read: 'Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract, #fields : [ #tag ] }'.
	self assert: abstract kind equals: #abstract.
	self assert: abstract isValueClass.
	self assert: abstract fields equals: #(#tag).
	self assert: abstract equalityKey equals: #(#tag).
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
		#note : ''kept''
	}
}'.
	schema := exception escapeSchema.
	self assert: schema tag equals: #ValidationFailure.
	self assert: schema delivery equals: #typed.
	self assert: schema fields equals: (Array with: #code -> #completedValue with: #fieldName -> #immutableText).
	self assert: schema fieldNames equals: #(#code #fieldName).
	self assert: (schema kindOf: #code) equals: #completedValue.
	self assert: schema omitting equals: (Array with: #workingObject -> nil).
	self assert: schema causalLimit equals: 16.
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
	self assert: definition classVariableNames equals: #(#Count #Armed #Plain #Quoted #var).
	self assert: definition classInstanceVariableNames equals: #(#cache #limit).
	self assert: (definition classVariables collect: [ :each | each form ]) equals: #(#constant #var #constant #var #constant).
	self assert: (definition classInstanceVariables collect: [ :each | each form ]) equals: #(#var #constant).
	self assert: (definition classVariables collect: [ :each | each printString ]) equals: #('Count' 'var Armed' 'Plain' 'var Quoted' 'var').
	self assert: (definition declaresVar: #Armed).
	self assert: (definition declaresVar: #cache).
	self deny: (definition declaresVar: #Count).
	self deny: (definition declaresVar: #limit).
	self assert: definition classVariables first isValue.
	#('''a b''' '''var a b''' '''1x''' '''self''' '''''') do: [ :entry |
		| error |
		error := self assertError: 'Class { #name : #A, #superclass : nil, #classVars : [ ' , entry , ' ] }' mentions: 'must be a variable name'.
		self assert: (error problem includesSubstring: 'ADR-014') description: error problem ].
	self assertError: 'Class { #name : #A, #superclass : nil, #classVars : [ ''X'', ''var X'' ] }' mentions: '#classVars names #X twice'.
	self assertError: 'Class { #name : #A, #superclass : nil, #instVars : [ ''var x'' ] }' mentions: 'an instance variable is always mutable'.
	self assertError: 'Class { #name : #A, #superclass : nil, #classVars : 3 }' mentions: '#classVars must be an array'.
	self assertError: 'Class { #name : #A, #superclass : nil, #classInstVars : [ 3 ] }' mentions: '#classInstVars must contain symbols or strings'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testReadsTheFormMarkersAndTheirRules [
	"ADR-021 F.1 (slice WS-B7.1's syntax): local, dynamic and once with an optional := rule."
	| definition |
	definition := self read: 'Class {
	#name : #Forms,
	#superclass : #IdentityObject,
	#classVars : [ ''local Cache := [ Dictionary new ]'', ''local Count'', ''dynamic Current := nil'', ''once Default := [ self new ]'', ''var Armed'', ''Plain'' ]
}'.
	self assert: definition classVariableNames equals: #(#Cache #Count #Current #Default #Armed #Plain).
	self assert: (definition classVariables collect: [ :each | each form ]) equals: #(#local #local #dynamic #once #var #constant).
	self assert: (definition classVariables collect: [ :each | each rule ]) equals: #('[ Dictionary new ]' nil 'nil' '[ self new ]' nil nil).
	self assert: definition classVariables first printString equals: 'local Cache := [ Dictionary new ]'.
	self assertError: 'Class { #name : #A, #superclass : nil, #classVars : [ ''var X := 1'' ] }' mentions: 'only local, dynamic and once take one'.
	self assertError: 'Class { #name : #A, #superclass : nil, #classVars : [ ''X := 1'' ] }' mentions: 'only local, dynamic and once take one'.
	self assertError: 'Class { #name : #A, #superclass : nil, #classVars : [ ''once X :='' ] }' mentions: 'empty initialisation rule'.
	self assertError: 'Class { #name : #A, #superclass : nil, #classVars : [ ''shared X'' ] }' mentions: 'must be a variable name'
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
A >> foo [ ^ 1 ]' mentions: 'reads headers, not files'.
	self assertError: 'Package { #name : #P }' mentions: '''Class'' or ''Extension'' expected, found "Package"'
]

{ #category : #tests }
ClassDefinitionReaderTest >> testKeepsTheStonSubsetAsData [
	| definition datum |
	definition := self read: 'Class { #name : #A, #superclass : nil, #a : [ 1, -2, ''it''''s'', #''q s'', #at:put:, nil, true, false, [ ], { } ], ''b'' : #c }'.
	datum := definition extraAt: #a.
	self assert: datum isReadOnly.
	self assert: datum equals: { 1. -2. 'it''s'. #'q s'. #at:put:. nil. true. false. #(). #() }.
	self assert: (definition extraAt: #b) equals: #c.
	self assert: (definition extra collect: [ :each | each key ]) equals: #(#a #b).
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
	self assert: (Array with: error line with: error column) equals: #(3 3).
	self assert: error problem equals: '''Class'' or ''Extension'' expected, found "Trait"'.
	self assert: error messageText equals: '3:3: ''Class'' or ''Extension'' expected, found "Trait"'.
	self assertError: '"unterminated comment' mentions: 'unterminated comment'
]
