"Tests of the ASCII kind (ADR-021 E.4 b, slice WS-A11.3; the ADR-001 amendment): completion
records that a String, Symbol or ByteArray value's bytes are all ASCII in the header's format kind
(variableByteAscii), so that String >> at: and size answer such a value in constant time — each
byte one character —, where at: on a completed String with other bytes decodes from the position
the runtime kept for that String (slice WS-K54: past its first 32 characters a loop over them
costs constant time a character) and size decodes the whole. Observed through the section 31 diagnostic RuntimeDiagnostics isAscii:. The kind is
set at completion only (ADR-015 section 5.1), by every path that completes a byte value — the image
builder's literals, the live compiler's, the primitives that answer a String, Symbol or ByteArray
— and never by a reader; at: and size answer the same characters for either kind, and equality
and hashing never observe it (the twins of the two kinds are mt-values' test, since only an image
of layout 8 holds an ASCII value of the plain kind). Runs under both executors."
Class {
	#name : #AsciiKindTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
AsciiKindTest >> stringOf: count copiesOf: aCharacter [
	"A String of count copies of aCharacter, built with a StringBuilder."
	| builder |
	builder := StringBuilder new.
	count timesRepeat: [ builder nextPut: aCharacter ].
	^ builder contents
]

{ #category : #tests }
AsciiKindTest >> testLiteralsOfAsciiBytesHaveTheKind [
	"The image builder's literals and the live compiler's: ASCII Strings, Symbols and ByteArrays,
	the empty String among them; no literal with a byte from 0x80 on, nor anything but a byte
	value."
	self assert: (RuntimeDiagnostics isAscii: 'text').
	self assert: (RuntimeDiagnostics isAscii: '').
	self assert: (RuntimeDiagnostics isAscii: #symbol).
	self assert: (RuntimeDiagnostics isAscii: #with:with:).
	self assert: (RuntimeDiagnostics isAscii: #[0 1 127]).
	self assert: (RuntimeDiagnostics isAscii: (Compiler evaluate: '''a literal of the live compiler''')).
	self assert: (RuntimeDiagnostics isAscii: (Compiler evaluate: '#liveCompilerSymbol')).
	self deny: (RuntimeDiagnostics isAscii: #[1 128]).
	self deny: (RuntimeDiagnostics isAscii: 'précis').
	self deny: (RuntimeDiagnostics isAscii: (Compiler evaluate: '''précis''')).
	#(3 $a nil true false 1.5) do: [ :each | self deny: (RuntimeDiagnostics isAscii: each) ].
	self deny: (RuntimeDiagnostics isAscii: #(1 2 3)).
	self deny: (RuntimeDiagnostics isAscii: OrderedCollection new).
	self deny: (RuntimeDiagnostics isAscii: (ByteBuffer new: 4)).
	self deny: (RuntimeDiagnostics isAscii: Object)
]

{ #category : #tests }
AsciiKindTest >> testEveryPrimitiveThatAnswersAByteValueGivesItTheKind [
	"A primitive that answers a fresh completed String, Symbol or ByteArray completes it, and
	completion gives it the kind when its bytes are all ASCII: a builder's contents
	(bytesDecodeUtf8), a run-time Symbol (stringAsSymbol), a Symbol's String (symbolAsString),
	an encoding (stringEncodeUtf8), a decoding, a buffer's copy (byteBufferAsByteArray), and what
	the corpus derives through them."
	| e fresh buffer |
	e := Character value: 233.
	self assert: (RuntimeDiagnostics isAscii: (self stringOf: 40 copiesOf: $x)).
	self deny: (RuntimeDiagnostics isAscii: (self stringOf: 40 copiesOf: e)).
	fresh := ('asciiKindTest' , 'FreshSymbol' , 42 printString) asSymbol.
	self assert: (RuntimeDiagnostics isAscii: fresh).
	self deny: (RuntimeDiagnostics isAscii: ('asciiKindTest' , (String with: e)) asSymbol).
	self assert: (RuntimeDiagnostics isAscii: #symbol asString).
	self assert: (RuntimeDiagnostics isAscii: 'abc' asByteArray).
	self deny: (RuntimeDiagnostics isAscii: (String with: e) asByteArray).
	self assert: (RuntimeDiagnostics isAscii: (#[97 98 99] decodeUtf8From: 1 to: 3)).
	self deny: (RuntimeDiagnostics isAscii: (#[195 169] decodeUtf8From: 1 to: 2)).
	self assert: (RuntimeDiagnostics isAscii: (#[195 169 97] decodeUtf8From: 3 to: 3)).
	buffer := ByteBuffer new: 4.
	buffer at: 1 put: 65; at: 2 put: 200.
	self assert: (RuntimeDiagnostics isAscii: (buffer byteArrayFrom: 1 to: 1)).
	self deny: (RuntimeDiagnostics isAscii: (buffer byteArrayFrom: 1 to: 2)).
	self assert: (RuntimeDiagnostics isAscii: ('hello world' copyFrom: 1 to: 5)).
	self assert: (RuntimeDiagnostics isAscii: 'abc' , 'def').
	self deny: (RuntimeDiagnostics isAscii: 'abc' , (String with: e)).
	self assert: (RuntimeDiagnostics isAscii: #[97 98] asString).
	self deny: (RuntimeDiagnostics isAscii: (String with: e) asByteArray asString).
	self assert: (RuntimeDiagnostics isAscii: 'abc' asUppercase).
	self assert: (RuntimeDiagnostics isAscii: 'abc' reversed).
	self assert: (RuntimeDiagnostics isAscii: 1234567 printString).
	self assert: (RuntimeDiagnostics isAscii: #(1 $a 'b') printString)
]

{ #category : #tests }
AsciiKindTest >> testAtAndSizeAnswerTheCharactersOfEitherKind [
	"An ASCII String of 16, 1024 and 16384 characters has the kind: at: answers each character
	and size the count, in constant time, and an index outside 1..size signals
	SubscriptOutOfBounds. Strings with a two-byte character — throughout, last or first — have the
	plain kind and answer the same way through the prefix check and the decoding."
	| umlaut |
	umlaut := Character value: 228.
	#(16 1024 16384) do: [ :n |
		| ascii |
		ascii := self stringOf: n copiesOf: $a.
		self assert: (RuntimeDiagnostics isAscii: ascii).
		self assert: n equals: ascii size.
		1 to: n do: [ :i | (ascii at: i) == $a ifFalse: [ self fail: 'at: ' , i printString ] ].
		self should: [ ascii at: 0 ] raise: SubscriptOutOfBounds.
		self should: [ ascii at: n + 1 ] raise: SubscriptOutOfBounds ].
	#(16 1024) do: [ :n |
		| plain mixed leading |
		plain := self stringOf: n copiesOf: umlaut.
		mixed := (self stringOf: n - 1 copiesOf: $a) , (String with: umlaut).
		leading := (String with: umlaut) , (self stringOf: n - 1 copiesOf: $a).
		{ plain. mixed. leading } do: [ :each |
			self deny: (RuntimeDiagnostics isAscii: each).
			self assert: n equals: each size.
			self should: [ each at: n + 1 ] raise: SubscriptOutOfBounds ].
		1 to: n do: [ :i | (plain at: i) == umlaut ifFalse: [ self fail: 'at: ' , i printString ] ].
		self assert: $a equals: (mixed at: n - 1).
		self assert: umlaut equals: (mixed at: n).
		self assert: umlaut equals: (leading at: 1).
		self assert: $a equals: (leading at: n) ].
	self assert: (RuntimeDiagnostics isAscii: #asciiKindProbe).
	self assert: 14 equals: #asciiKindProbe size.
	self assert: $K equals: (#asciiKindProbe at: 6).
	self deny: (RuntimeDiagnostics isAscii: 'tête').
	self assert: 4 equals: 'tête' size.
	self assert: (Character value: 234) equals: ('tête' at: 2).
	self assert: $e equals: ('tête' at: 4)
]

{ #category : #tests }
AsciiKindTest >> testAtAnswersEveryCharacterOfALongPlainStringInAnyOrder [
	"A String of 16384 characters of one to four bytes has the plain kind: at: answers each of its
	characters forward, backward, by strides, in turn with a second such String and across
	collections, decoded from the position it read last in each String rather than from the first
	byte (slice WS-K54), so that every scan here is linear in the length; an index outside 1..size
	still signals SubscriptOutOfBounds."
	| codes n characters others text other |
	codes := #(97 228 8594 119070 10 122).
	n := 16384.
	characters := (1 to: n) collect: [ :i | Character value: (codes at: i \\ codes size + 1) ].
	others := (1 to: n) collect: [ :i | Character value: (codes at: i + 3 \\ codes size + 1) ].
	text := String withAll: characters.
	other := String withAll: others.
	self deny: (RuntimeDiagnostics isAscii: text).
	self assert: n equals: text size.
	1 to: n do: [ :i |
		(text at: i) == (characters at: i) ifFalse: [ self fail: 'forward at: ' , i printString ] ].
	n to: 1 by: -1 do: [ :i |
		(text at: i) == (characters at: i) ifFalse: [ self fail: 'backward at: ' , i printString ] ].
	1 to: n by: 37 do: [ :i |
		(text at: i) == (characters at: i) ifFalse: [ self fail: 'by 37 at: ' , i printString ] ].
	1 to: n // 2 do: [ :i |
		(text at: i) == (characters at: i) ifFalse: [ self fail: 'first half at: ' , i printString ] ].
	RuntimeDiagnostics collectGarbage.
	RuntimeDiagnostics collectGarbage.
	n // 2 + 1 to: n do: [ :i |
		(text at: i) == (characters at: i) ifFalse: [ self fail: 'second half at: ' , i printString ].
		(other at: i) == (others at: i) ifFalse: [ self fail: 'the other at: ' , i printString ] ].
	self
		assert: (String withAll: (characters copyFrom: 9001 to: 9010))
		equals: (text copyFrom: 9001 to: 9010).
	self should: [ text at: 0 ] raise: SubscriptOutOfBounds.
	self should: [ text at: n + 1 ] raise: SubscriptOutOfBounds
]

{ #category : #tests }
AsciiKindTest >> testTheKindSurvivesCollectionsAndNoReaderSetsIt [
	"The collector copies the kind with the header. A String of the plain kind stays so however
	it is read: the kind is decided at completion only (ADR-015 section 5.1)."
	| ascii plain |
	ascii := self stringOf: 300 copiesOf: $z.
	plain := (self stringOf: 300 copiesOf: $z) , (String with: (Character value: 252)).
	1 to: 301 do: [ :i | plain at: i ].
	plain size.
	(StringBuilder new nextPutAll: plain; yourself) contents.
	RuntimeDiagnostics collectGarbage.
	self assert: (RuntimeDiagnostics isAscii: ascii).
	self deny: (RuntimeDiagnostics isAscii: plain).
	self assert: $z equals: (ascii at: 300).
	self assert: 301 equals: plain size
]

{ #category : #tests }
AsciiKindTest >> testValuesOfTheKindAreEqualAndHashAsTheirContents [
	"Equality and hashing read the bytes: an ASCII String built three ways is equal to and hashes
	like the literal, and a String is never equal to the Symbol or the ByteArray of its bytes."
	| built joined decoded |
	built := self stringOf: 3 copiesOf: $q.
	joined := 'q' , 'qq'.
	decoded := #[113 113 113] decodeUtf8From: 1 to: 3.
	{ built. joined. decoded } do: [ :each |
		self assert: (RuntimeDiagnostics isAscii: each).
		self assert: 'qqq' equals: each.
		self assert: 'qqq' hash equals: each hash ].
	self deny: 'qqq' = #qqq.
	self deny: 'qqq' = #[113 113 113].
	self assert: #qqq == 'qqq' asSymbol
]
