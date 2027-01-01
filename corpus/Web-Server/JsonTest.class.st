"Reading and writing the JSON shapes the tool protocol uses, including escapes, surrogate pairs, numbers and malformed input."
Class {
	#name : #JsonTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #tests }
JsonTest >> testParsesTheToolRequest [
	| request args |
	request := Json parse: '{"id": 7, "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
	self assert: (request at: 'id') equals: 7.
	self assert: (request at: 'op') equals: 'eval.evaluate'.
	args := request at: 'args'.
	self assert: (args at: 'source') equals: '3 + 4'.
	self assert: request size equals: 3
]

{ #category : #tests }
JsonTest >> testParsesLiteralsAndNumbers [
	self assert: (Json parse: 'true') equals: true.
	self assert: (Json parse: ' false ') equals: false.
	self assert: (Json parse: 'null') isNil.
	self assert: (Json parse: '-12') equals: -12.
	self assert: (Json parse: '0') equals: 0.
	self assert: (Json parse: '3.5') equals: 3.5.
	self assert: (Json parse: '1e3') equals: 1000.0.
	self assert: (Json parse: '2.5E-1') equals: 0.25.
	self assert: (Json parse: '-0.5e+1') equals: -5.0
]

{ #category : #tests }
JsonTest >> testParsesStringsWithEscapes [
	| parsed |
	parsed := Json parse: '"a\"b\\c\/d\n\té😀"'.
	self assert: parsed size equals: 11.
	self assert: (parsed at: 1) equals: $a.
	self assert: (parsed at: 2) asInteger equals: 34.
	self assert: (parsed at: 4) asInteger equals: 92.
	self assert: (parsed at: 6) asInteger equals: 47.
	self assert: (parsed at: 8) asInteger equals: 10.
	self assert: (parsed at: 9) asInteger equals: 9.
	self assert: (parsed at: 10) asInteger equals: 16rE9.
	self assert: (parsed at: 11) asInteger equals: 16r1F600
]

{ #category : #tests }
JsonTest >> testRoundTripsALongTextWithNonAsciiCharacters [
	"Both passes run over the text's UTF-8 bytes (slice WS-E8.1: a class's Tonel export is tens of kilobytes with em dashes and section signs, and indexing a non-ASCII String decodes it from its start): a long text of multi-byte characters, quotes, backslashes and control characters renders to one JSON string whose bytes are the text's UTF-8 with the escapes, and parses back to the same text, inside an object as the protocol carries it."
	| piece builder text rendered parsed |
	piece := 'Tonel — §28.3 ·  "quoted" \ tab:	é 😀 line
'.
	builder := StringBuilder new.
	1 to: 400 do: [ :each | builder nextPutAll: piece ].
	text := builder contents.
	self assert: text size equals: 400 * piece size.
	rendered := Json render: (Dictionary new at: 'tonel' put: text; yourself).
	self assert: (rendered beginsWith: '{"tonel":"Tonel — §28.3 ·  \"quoted\" \\ tab:\té 😀 line\n').
	self deny: (rendered utf8Encoded includes: 9).
	parsed := Json parse: rendered.
	self assert: (parsed at: 'tonel') size equals: text size.
	self assert: (parsed at: 'tonel') equals: text.
	self assert: (Json parse: (Json render: piece)) equals: piece
]

{ #category : #tests }
JsonTest >> testParsesArraysAndNesting [
	| parsed |
	parsed := Json parse: '[1, [2, 3], {"k": []}, "x"]'.
	self assert: parsed size equals: 4.
	self assert: (parsed at: 1) equals: 1.
	self assert: (parsed at: 2) equals: #(2 3) asArray.
	self assert: ((parsed at: 3) at: 'k') size equals: 0.
	self assert: (parsed at: 4) equals: 'x'.
	self assert: (Json parse: '[]') size equals: 0.
	self assert: (Json parse: '{}') size equals: 0
]

{ #category : #tests }
JsonTest >> testRejectsMalformedText [
	self should: [ Json parse: '' ] raise: Error.
	self should: [ Json parse: '{' ] raise: Error.
	self should: [ Json parse: '[1,]' ] raise: Error.
	self should: [ Json parse: '"abc' ] raise: Error.
	self should: [ Json parse: '{"a" 1}' ] raise: Error.
	self should: [ Json parse: '{1: 2}' ] raise: Error.
	self should: [ Json parse: 'tru' ] raise: Error.
	self should: [ Json parse: '1 2' ] raise: Error.
	self should: [ Json parse: '"\ud800"' ] raise: Error.
	self should: [ Json parse: '"\x"' ] raise: Error.
	self should: [ Json parse: '01' ] raise: Error.
	self should: [ Json parse: '-' ] raise: Error
]

{ #category : #tests }
JsonTest >> testRendersValues [
	self assert: (Json render: nil) equals: 'null'.
	self assert: (Json render: true) equals: 'true'.
	self assert: (Json render: false) equals: 'false'.
	self assert: (Json render: 42) equals: '42'.
	self assert: (Json render: -7) equals: '-7'.
	self assert: (Json render: 1.5) equals: '1.5'.
	self assert: (Json render: 'a"b\c') equals: '"a\"b\\c"'.
	self assert: (Json render: #(1 2 3)) equals: '[1,2,3]'.
	self assert: (Json render: #sym) equals: '"sym"'.
	self assert: (Json render: (OrderedCollection new add: 'x'; yourself)) equals: '["x"]'
]

{ #category : #tests }
JsonTest >> testRendersControlCharactersEscaped [
	| text |
	text := '"\n\t\r\b\f\u0001\u001f"'.
	self assert: (Json render: (Json parse: text)) equals: text
]

{ #category : #tests }
JsonTest >> testRendersDictionaries [
	| dictionary text |
	dictionary := Dictionary new.
	dictionary at: 'id' put: 1.
	self assert: (Json render: dictionary) equals: '{"id":1}'.
	dictionary at: 'result' put: (Dictionary new at: 'printString' put: '7'; yourself).
	dictionary at: 'list' put: { 1. 2 }.
	text := Json render: dictionary.
	self assert: (Json parse: text) equals: dictionary.
	"An array literal is rendered as the Array with its elements is; what is read back is an Array."
	self assert: (Json render: #(1 (2 'x') nil)) equals: '[1,[2,"x"],null]'
]

{ #category : #tests }
JsonTest >> testRendersUnicodeAsUtf8 [
	| text |
	text := Json render: (Json parse: '"é€"').
	self assert: text size equals: 4.
	self assert: text utf8Encoded equals: #[34 195 169 226 130 172 34]
]

{ #category : #tests }
JsonTest >> testAHugeExponentIsReadAtOnce [
	"No power of ten is computed for it: until 0.9.2 these did not end."
	self assert: (Json parse: '1e2147483647') equals: Float infinity.
	self assert: (Json parse: '-1e2147483647') equals: Float infinity negated.
	self assert: (Json parse: '1e-2147483647') equals: 0.0.
	self assert: (Json parse: '12.5e99999999999999999999') equals: Float infinity.
	self assert: (Json parse: '0e2147483647') equals: 0.0.
	self assert: (Json parse: '0.000e2147483647') equals: 0.0.
	self assert: ((Json parse: '[1e2147483647, 7]') at: 2) equals: 7
]

{ #category : #tests }
JsonTest >> testReadsTheNearestFloatOverTheWholeRange [
	"Up to the ends of the range, and with more digits than a Float holds."
	self assert: (Json parse: '1.7976931348623157e308') equals: Float fmax.
	self assert: (Json parse: '1e309') equals: Float infinity.
	self assert: (Json parse: '0.1e309') equals: 1.0e308.
	self assert: (Json parse: '2.2250738585072014e-308') equals: (2.0 raisedTo: -1022).
	self assert: (Json parse: '5e-324') > 0.0.
	self assert: (Json parse: '1e-324') equals: 0.0.
	self assert: (Json parse: (String new: 400 withAll: $1) , 'e-399') equals: 1.1111111111111112.
	self assert: (Json parse: '0.' , (String new: 400 withAll: $0) , '25e401') equals: 2.5.
	self assert: (Json parse: '15' , (String new: 307 withAll: $0) , '.5') equals: 1.5e308.
	self assert: (Json parse: '0.1') equals: 0.1.
	self assert: (Json parse: '-1234.5') equals: -1234.5
]

{ #category : #tests }
JsonTest >> testReadsArraysAndObjectsUpToTheirDepth [
	"1,024 in each other, of one kind or of both, and as many beside each other as there are."
	| repeat levels |
	repeat := [ :text :count | String streamContents: [ :out | count timesRepeat: [ out nextPutAll: text ] ] ].
	levels := [ :value | | var rest var count |
		rest := value.
		count := 0.
		[ rest = 7 ] whileFalse: [
			rest := rest isArray ifTrue: [ rest at: 1 ] ifFalse: [ rest at: 'a' ].
			count := count + 1 ].
		count ].
	self assert: Json maxDepth equals: 1024.
	#(#('[' ']' 1024) #('{"a":' '}' 1024) #('[{"a":' '}]' 512)) do: [ :each | | text |
		text := (repeat value: (each at: 1) value: (each at: 3)) , '7' , (repeat value: (each at: 2) value: (each at: 3)).
		self assert: (levels value: (Json parse: text)) equals: 1024 ].
	self assert: (Json parse: '[' , (repeat value: '[],{"a":[]},' value: 2000) , '[[]]]') size equals: 4001
]

{ #category : #tests }
JsonTest >> testRefusesATextThatIsNestedDeeper [
	"The first array or object too many is refused where it opens, whether the text goes on or ends there."
	| repeat |
	repeat := [ :text :count | String streamContents: [ :out | count timesRepeat: [ out nextPutAll: text ] ] ].
	#(#('[' 1025 '' 1025) #('[' 1025 '7' 1025) #('[' 100000 '' 1025) #('{"a":' 1025 '1' 5121) #('[{"a":' 512 '[]' 3073) #('[{"a":' 512 ' {}' 3074)) do: [ :each |
		self
			assert: ([ Json parse: (repeat value: (each at: 1) value: (each at: 2)) , (each at: 3) ]
				on: Error
				do: [ :error | error return: error messageText ])
			equals: 'JSON text nested more than 1024 levels deep, at byte ' , (each at: 4) printString ]
]

{ #category : #tests }
JsonTest >> testReadsANumberOfManyDigitsAtOnce [
	| digits |
	digits := String streamContents: [ :out | 25000 timesRepeat: [ out nextPutAll: '7013' ] ].
	self assert: (Json parse: '[-' , digits , ', 1]') equals: { digits asInteger negated. 1 }.
	self assert: (Json parse: '0.' , digits) equals: 0.7013701370137013.
	self assert: (Json parse: digits , 'e-100000') equals: 0.7013701370137013
]

{ #category : #tests }
JsonTest >> testRefusesANumberOfMoreDigits [
	"parse:maxDigits: counts the digits of each run; everything else in the text is read as ever. What is not
	read is an Error, or what parse:maxDigits:unread: has for it."
	| read |
	read := [ :text | Json parse: text maxDigits: 5 ].
	self assert: (read value: '{"a":[12345,-12345,12345.12345,1e00002],"b":"123456"}') equals: (Json parse: '{"a":[12345,-12345,12345.12345,1e00002],"b":"123456"}').
	#('123456' '1.123456' '1e000001' '0.123456e1' '1.5E-123456') do: [ :text |
		#('[' '[-') do: [ :start |
			self
				assert: 'JSON number with more than 5 digits in a row, at byte 2'
				equals: ([ read value: start , text , ',7]' ] on: Error do: [ :error | error return: error messageText ]).
			self assert: #(unread 7) asArray equals: (Json parse: start , text , ',7]' maxDigits: 5 unread: #unread) ] ].
	#('012345' '123456.' '123456e' '123456x') do: [ :text |
		self should: [ read value: text ] raise: Error ]
]

{ #category : #tests }
JsonTest >> testWritesNullForWhatIsNoNumberInJson [
	"RFC 8259, section 6: infinities and NaN cannot be represented. NaN equals itself here (§1.5)."
	self assert: '[null,null,null,0.5]' equals: (Json render: { Float nan. Float infinity. Float infinity negated. 0.5 }).
	self assert: nil equals: (Json parse: (Json render: Float nan))
]

{ #category : #tests }
JsonTest >> testSaysWhereATextIsWrong [
	"The byte, counted from 1, of what does not belong there; the end of the text is one behind its last byte."
	#(('' 1 'unexpected end of JSON text') ('[1, 2' 6 'unexpected end of JSON text') ('"abc' 5 'unexpected end of JSON text')
		('1 2' 3 'JSON text continues after the value') ('{"a": 1,}' 9 'JSON object keys must be strings')
		('{"a" 1}' 6 'unexpected character in JSON text') ('[1,]' 4 'unexpected character in JSON text')
		('[tru]' 5 'invalid literal in JSON text') ('{"a":1;' 7 'expected a comma or closing brace in JSON object')
		('[1 2]' 4 'expected a comma or closing bracket in JSON array') ('"é\q"' 4 'unknown escape in JSON string')
		('"a\ud800"' 3 'lone high surrogate in JSON string') ('"\ud800\u0041"' 8 'invalid low surrogate in JSON string')
		('"\udc00"' 2 'lone low surrogate in JSON string') ('"\u00g0"' 6 'invalid unicode escape in JSON string')
		('[-]' 3 'digit expected in JSON number') ('[01]' 2 'leading zero in JSON number')
		('1.' 3 'digit expected after the decimal point') ('1e+' 4 'digit expected in JSON exponent')) do: [ :each |
			self
				assert: each last , ', at byte ' , (each at: 2) printString
				equals: ([ Json parse: each first ] on: Error do: [ :error | error return: error messageText ]) ].
	self
		assert: 'control character in JSON string, at byte 3'
		equals: ([ Json parse: '"a' , String lf , '"' ] on: Error do: [ :error | error return: error messageText ])
]
