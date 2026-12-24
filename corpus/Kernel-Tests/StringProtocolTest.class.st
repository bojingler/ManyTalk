"String's protocol from the library audit's L1c table (slice WS-L1c): asNumber reading every
numeric literal through Number class >> readFrom: (it read only an Integer's digits), the
magnitude messages, splitting, trimming, case, matching, joining and formatting, and the class
side's lf, crlf, with:with: to with:with:with:with:, new:withAll: and streamContents: (D174 (6)).
Each answer's class is pinned with its contents: a String, never a Symbol, and a value."
Class {
	#name : #StringProtocolTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
StringProtocolTest >> testAsNumberReadsEveryNumericLiteral [
	self assert: 42 equals: '42' asNumber.
	self assert: -2 equals: '-2' asNumber.
	self assert: 3.14 equals: '3.14' asNumber.
	self assert: Float equals: '3.14' asNumber class.
	self assert: 255 equals: '16rFF' asNumber.
	self assert: 1000 equals: '1e3' asNumber.
	self assert: 1.5e10 equals: '1.5e10' asNumber.
	self assert: 1 equals: '1/3' asNumber.
	self assert: 12 equals: '  12 apples' asNumber.
	self assert: 1.50s2 equals: '1.50s2' asNumber.
	self assert: 2 equals: '1.50s2' asNumber scale.
	self assert: nil equals: '1s1001' asNumber.
	self assert: nil equals: 'abc' asNumber.
	self assert: nil equals: '' asNumber
]

{ #category : #tests }
StringProtocolTest >> testMagnitude [
	self assert: ('b' between: 'a' and: 'c').
	self deny: ('d' between: 'a' and: 'c').
	self assert: 'b' equals: ('a' max: 'b').
	self assert: 'a' equals: ('a' min: 'b')
]

{ #category : #tests }
StringProtocolTest >> testSplitting [
	self assert: #('a' 'b' 'c') asArray equals: ('a,b;;c' subStrings: ',;').
	self assert: #('a' 'b') asArray equals: ' a  b ' subStrings.
	self assert: #('a' '' 'b' '') asArray equals: ('a,,b,' tokensBasedOn: $,).
	self assert: #('') asArray equals: ('' tokensBasedOn: $,).
	self assert: (Array with: 'one' with: 'two' with: '' with: 'four')
		equals: ('one' , String cr , 'two' , String crlf , String lf , 'four' , String lf) lines.
	self assert: #() asArray equals: '' lines.
	self assert: #('x') asArray equals: 'x' lines
]

{ #category : #tests }
StringProtocolTest >> testTrimmingAndCase [
	self assert: 'a b' equals: '  a b	' trimBoth.
	self assert: 'a b' equals: '  a b  ' trimSeparators.
	self assert: 'Hello' equals: 'hello' capitalized.
	self assert: '' equals: '' capitalized.
	self assert: String equals: #abc capitalized class.
	self assert: '   ab' equals: ('ab' padLeftTo: 5).
	self assert: 'abc' equals: ('abc' padLeftTo: 2)
]

{ #category : #tests }
StringProtocolTest >> testSearching [
	self assert: ('Hello World' includesSubstring: 'world' caseSensitive: false).
	self deny: ('Hello World' includesSubstring: 'world' caseSensitive: true).
	self assert: ('Hello World' includesSubstring: 'World' caseSensitive: true).
	self assert: ('hello' startsWith: 'he').
	self deny: ('hello' startsWith: 'lo')
]

{ #category : #tests }
StringProtocolTest >> testMatch [
	"The receiver is the pattern: * any run of characters, # one character, ASCII case ignored."
	self assert: ('a*c' match: 'abbbc').
	self assert: ('a*c' match: 'ac').
	self assert: ('*' match: '').
	self assert: ('h#llo' match: 'HELLO').
	self deny: ('a*c' match: 'abd').
	self deny: ('a#c' match: 'ac').
	self assert: ('*.st' match: 'Object.class.st').
	self assert: ('*a*b*' match: 'xxaxxbxx').
	self deny: ('abc' match: 'abcd')
]

{ #category : #tests }
StringProtocolTest >> testJoinAndFormat [
	self assert: 'a, b, c' equals: (', ' join: #('a' 'b' 'c')).
	self assert: '1-2' equals: ('-' join: #(1 2)).
	self assert: '' equals: (', ' join: #()).
	self assert: 'x is 3, y is 4' equals: ('{1} is {2}, {3} is {4}' format: #('x' 3 'y' 4)).
	self assert: 'Hi Ann' equals: ('Hi {name}' format: (Dictionary new at: 'name' put: 'Ann'; yourself)).
	self assert: 'Hi Bo' equals: ('Hi {name}' format: (Dictionary new at: #name put: 'Bo'; yourself)).
	self assert: '{1} is 1' equals: ('\{1} is {1}' format: #(1))
]

{ #category : #tests }
StringProtocolTest >> testClassSide [
	self assert: 1 equals: String lf size.
	self assert: (Character value: 10) equals: String lf first.
	self assert: (String with: Character cr with: Character lf) equals: String crlf.
	self assert: 'ab' equals: (String with: $a with: $b).
	self assert: 'abc' equals: (String with: $a with: $b with: $c).
	self assert: 'abcd' equals: (String with: $a with: $b with: $c with: $d).
	self assert: 'xxx' equals: (String new: 3 withAll: $x).
	self assert: String equals: (String new: 3 withAll: $x) class.
	self assert: 'a3' equals: (String streamContents: [ :stream | stream nextPutAll: 'a'; print: 3 ]).
	self assert: String equals: (String streamContents: [ :stream | ]) class
]

{ #category : #tests }
StringProtocolTest >> testWriteStreamIsABuilder [
	"D174 (6): a String is a value; its writeStream is a StringBuilder."
	| stream |
	stream := 'ignored' writeStream.
	self assert: StringBuilder equals: stream class.
	stream nextPutAll: 'ab'; space: 2; tab: 1; lf; nextPut: $c.
	self assert: 'ab  ' , (String with: Character tab with: Character lf) , 'c' equals: stream contents
]
