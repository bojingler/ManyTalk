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
JsonTest >> testParsesArraysAndNesting [
	| parsed |
	parsed := Json parse: '[1, [2, 3], {"k": []}, "x"]'.
	self assert: parsed size equals: 4.
	self assert: (parsed at: 1) equals: 1.
	self assert: (parsed at: 2) equals: #(2 3).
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
	dictionary at: 'list' put: #(1 2).
	text := Json render: dictionary.
	self assert: (Json parse: text) equals: dictionary
]

{ #category : #tests }
JsonTest >> testRendersUnicodeAsUtf8 [
	| text |
	text := Json render: (Json parse: '"é€"').
	self assert: text size equals: 4.
	self assert: text utf8Encoded equals: #[34 195 169 226 130 172 34]
]
