"I am a literal constant (mt_syntax::ast::Expression::Literal) other than a literal array
(LiteralArrayNode): kind names the class of literal and value holds the object the compiled code
will carry — #integer (an Integer, a LargeInteger beyond the SmallInteger range; text keeps the
spelling, 16rFF or 1e3, with a leading - for a negative literal), #float (a Float, the binary64
NumberParts gives the text), #scaledDecimal (a ScaledDecimal, NumberParts scaledDecimalValue, the
administrator's decision D175; nil for one written with a radix or with a scale above 1000, which
the back end refuses as the Rust lowering does; text keeps the spelling and scale answers the written or
implied scale), #string (a String with '' resolved), #symbol (a Symbol, from #foo,
#at:put:, #+, #'quoted' or ##foo), #character (a Character), #byteArray (a ByteArray from #[1 2]),
#nil, #true and #false (the constants). Inside a primitive: pragma a bare identifier argument is a
#symbol literal (error: ec). My span is the literal's, including a leading -."
Class {
	#name : #LiteralNode,
	#superclass : #ProgramNode,
	#instVars : [ 'kind', 'value', 'text' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
LiteralNode class >> kind: aSymbol value: anObject text: aString start: aStart end: anEnd [
	^ self new setKind: aSymbol value: anObject text: aString; setStart: aStart end: anEnd; yourself
]

{ #category : #'instance creation' }
LiteralNode class >> kind: aSymbol value: anObject start: aStart end: anEnd [
	^ self kind: aSymbol value: anObject text: nil start: aStart end: anEnd
]

{ #category : #initialization }
LiteralNode >> setKind: aSymbol value: anObject text: aString [
	kind := aSymbol.
	value := anObject.
	text := aString
]

{ #category : #accessing }
LiteralNode >> kind [
	"#integer, #float, #scaledDecimal, #string, #symbol, #character, #byteArray, #nil, #true or
	#false."
	^ kind
]

{ #category : #accessing }
LiteralNode >> value [
	"The literal object; nil for the literal nil and for a scaled decimal the back end refuses."
	^ value
]

{ #category : #accessing }
LiteralNode >> text [
	"The spelling of a numeric literal (with a leading - when negative); nil otherwise."
	^ text
]

{ #category : #accessing }
LiteralNode >> scale [
	"The scale of a scaled decimal (its digits after s, or its number of fraction digits), nil
	for any other literal."
	| parts |
	kind == #scaledDecimal ifFalse: [ ^ nil ].
	parts := NumberParts parse: text.
	^ parts isNil ifTrue: [ nil ] ifFalse: [ parts scale ]
]

{ #category : #testing }
LiteralNode >> isLiteralNode [
	^ true
]

{ #category : #testing }
LiteralNode >> isNumber [
	^ kind == #integer or: [ kind == #float or: [ kind == #scaledDecimal ] ]
]

{ #category : #printing }
LiteralNode >> printOn: aStream [
	"The prefix form of the Rust parser's tests: numbers by their text, 'strings', #symbols,
	$characters, #[n] for a byte array of n bytes, nil, true and false."
	self isNumber ifTrue: [ ^ aStream nextPutAll: text ].
	kind == #string ifTrue: [ ^ aStream nextPut: $'; nextPutAll: value; nextPut: $' ].
	kind == #symbol ifTrue: [ ^ aStream nextPut: $#; nextPutAll: value asString ].
	kind == #character ifTrue: [ ^ aStream nextPut: $$; nextPut: value ].
	kind == #byteArray ifTrue: [ ^ aStream nextPutAll: '#['; print: value size; nextPut: $] ].
	aStream nextPutAll: kind asString
]
