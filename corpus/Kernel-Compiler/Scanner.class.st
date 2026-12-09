"I am the lexical analyser of the in-image compiler (ADR-021 B.1), the mirror of mt_syntax::lexer:
I turn a source String into the tokens of Smalltalk-80 with the Pharo-era conventions ADR-004
lists, exactly the token classes mt_syntax::lexer::TokenKind produces — #identifier (a name,
reserved words included), #keyword (one part, at:), #binary (a maximal run of + - * / \ < > = ~ @ %
| & ? , ! and the Unicode operators · × ÷ ±; | and < > are binary tokens too, the Parser decides when
they delimit temporaries or pragmas), #integer (42, 16rFF, 1e3, 2r-101), #float (1.5, 1.0e-5,
2r1.1e2, 1e-3), #scaledDecimal (1.5s2, 3s), #string, #symbol (#foo, #at:put:, #+, #'quoted',
##foo), #character ($a, $ ), #assign, #caret, #period, #semicolon, #colon, #leftParen, #rightParen,
#leftBracket, #rightBracket, #leftBrace, #rightBrace, #literalArrayOpen (#(), #byteArrayOpen (#[)
and #eof. A - is always a binary token; the Parser fuses a lone - with an adjacent number where a
primary is expected. Comments are skipped and their spans recorded (comments). Numbers are scanned by
NumberParts, which the Parser also uses to convert a literal's text exactly.

I scan the UTF-8 bytes of the source (bytes), so a token's start and end are byte offsets, 0-based
and half-open, as a Rust Span counts them — the offsets the compiled block's source span (B.2) and
every CompileError carry —; a position's one-based line and column, in characters, are counted on
demand (lineAndColumnAt:, Span::line_column: CR, LF and CRLF each end a line). The separators are
space, tab, CR, LF, form feed and NUL; an identifier starts with a letter or _ and continues with
letters, digits and _, where a letter beyond ASCII is approximated (Latin-1's letters and every
code point from U+0100 on, the lexer consulting Unicode's alphabetic property instead: a departure
recorded in ADR-021's implementation notes of slice WS-B6.1, which only touches sources the Rust
compiler rejects).

I stream: next scans one token and answers its kind, leaving tokenKind, tokenStart and tokenEnd
to read, so the Parser allocates nothing per token; tokenText decodes the covered text, currentToken
materialises a Token value and tokensOf: answers a whole source's tokens for tests and
ClassDefinitionReader's declarations, their positions counted in one pass (linesAndColumnsOf:in:,
slice WS-K78). The values of the quoted literals come from the bytes too (unquotedFrom:to:,
symbolBodyFrom:to:; slice WS-B8.2): a quote and a hash are bytes no multi-byte sequence contains, so
the bytes between the quotes, one quote of each doubled pair dropped, decode once to the literal's
characters, in time linear in its length whatever its characters — unquoting the decoded String by
index was quadratic in the length of a literal holding a non-ASCII character, whose String indexes
its characters in linear time (String >> at:, ADR-021 E.4 b).

A lexical error — an unterminated comment or string, a character expected after $, a literal
expected after #, a malformed number, an unexpected character — is the token kind #error with the
lexer's own message in problem and the error's span in tokenStart and tokenEnd; the Parser signals
it as a ParseError when the error token is reached, as the Rust parser surfaces a lexical error in
its lookahead. The class side holds the character classes the Parser and the header reader share."
Class {
	#name : #Scanner,
	#superclass : #IdentityObject,
	#instVars : [ 'source', 'bytes', 'size', 'position', 'tokenKind', 'tokenStart', 'tokenEnd', 'problem', 'comments' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
Scanner class >> on: aString [
	"A scanner over aString, positioned before its first token."
	^ self new setSource: aString
]

{ #category : #scanning }
Scanner class >> tokensOf: aString [
	"Every token of aString as a Token value, the #eof token last (Lexer::tokenize); a lexical
	error is signalled as a ParseError. The tokens' lines and columns are counted in one pass
	(linesAndColumnsOf:in:), not each from the start as currentToken counts one (slice WS-K78)."
	| scanner parts positions |
	scanner := self on: aString.
	parts := OrderedCollection new.
	[ scanner next == #eof ] whileFalse: [
		scanner tokenKind == #error ifTrue: [
			^ (ParseError problem: scanner problem start: scanner tokenStart end: scanner tokenEnd in: aString) signal ].
		parts add: scanner tokenParts ].
	parts add: scanner tokenParts.
	positions := self linesAndColumnsOf: (parts collect: [ :each | each at: 2 ]) asArray in: aString.
	^ (1 to: parts size) asArray collect: [ :index |
		| part position |
		part := parts at: index.
		position := positions at: index.
		Token kind: (part at: 1) start: (part at: 2) end: (part at: 3) line: (position at: 1) column: (position at: 2) text: (part at: 4) ]
]

{ #category : #'character classes' }
Scanner class >> reservedWords [
	"The pseudo-variables and the three literal constants (lexer::RESERVED_WORDS)."
	^ #(#self #super #thisContext #nil #true #false)
]

{ #category : #'character classes' }
Scanner class >> isReservedWord: aName [
	"Whether the String or Symbol aName is one of the reserved words."
	^ self reservedWords includes: aName asSymbol
]

{ #category : #'character classes' }
Scanner class >> isLiteralWord: aName [
	"Whether aName is nil, true or false: a literal as a primary, a unary selector after one."
	^ #(#nil #true #false) includes: aName asSymbol
]

{ #category : #'character classes' }
Scanner class >> isBinaryCodePoint: aCodePoint [
	"Whether the code point may form a binary selector: + - * / \ < > = ~ @ % | & ? , ! and the
	Unicode operators · × ÷ ± (lexer::is_binary_char)."
	aCodePoint < 128 ifTrue: [
		^ aCodePoint = 43 or: [ aCodePoint = 45 or: [ aCodePoint = 42 or: [ aCodePoint = 47 or: [
			aCodePoint = 92 or: [ aCodePoint = 60 or: [ aCodePoint = 62 or: [ aCodePoint = 61 or: [
			aCodePoint = 126 or: [ aCodePoint = 64 or: [ aCodePoint = 37 or: [ aCodePoint = 124 or: [
			aCodePoint = 38 or: [ aCodePoint = 63 or: [ aCodePoint = 44 or: [ aCodePoint = 33 ] ] ] ] ] ] ] ] ] ] ] ] ] ] ] ].
	^ aCodePoint = 183 or: [ aCodePoint = 215 or: [ aCodePoint = 247 or: [ aCodePoint = 177 ] ] ]
]

{ #category : #'character classes' }
Scanner class >> isLetterCodePoint: aCodePoint [
	"Whether the code point may start an identifier (with _): an ASCII letter, a Latin-1 letter
	(ª µ º and À to ÿ without × and ÷), and — the approximation of char::is_alphabetic the image
	affords — every code point from U+0100 on."
	aCodePoint < 128 ifTrue: [ ^ (aCodePoint between: 97 and: 122) or: [ aCodePoint between: 65 and: 90 ] ].
	aCodePoint < 192 ifTrue: [ ^ aCodePoint = 170 or: [ aCodePoint = 181 or: [ aCodePoint = 186 ] ] ].
	aCodePoint < 256 ifTrue: [ ^ aCodePoint ~= 215 and: [ aCodePoint ~= 247 ] ].
	^ true
]

{ #category : #'character classes' }
Scanner class >> isSeparatorByte: aByte [
	"Space, tab, LF, CR, form feed and NUL (lexer::is_separator)."
	^ aByte = 32 or: [ aByte = 9 or: [ aByte = 10 or: [ aByte = 13 or: [ aByte = 12 or: [ aByte = 0 ] ] ] ] ]
]

{ #category : #'utf-8' }
Scanner class >> utf8LengthAt: anOffset inBytes: aByteArray [
	"The byte length of the UTF-8 sequence starting at the 0-based offset, 0 beyond the end."
	| lead |
	anOffset >= aByteArray size ifTrue: [ ^ 0 ].
	lead := aByteArray at: anOffset + 1.
	lead < 192 ifTrue: [ ^ 1 ].
	lead < 224 ifTrue: [ ^ 2 ].
	lead < 240 ifTrue: [ ^ 3 ].
	lead < 248 ifTrue: [ ^ 4 ].
	^ 1
]

{ #category : #'utf-8' }
Scanner class >> codePointAt: anOffset inBytes: aByteArray [
	"The code point of the UTF-8 sequence starting at the 0-based offset (an invalid lead byte
	stands for itself)."
	| lead length var value var index |
	lead := aByteArray at: anOffset + 1.
	length := self utf8LengthAt: anOffset inBytes: aByteArray.
	length = 1 ifTrue: [ ^ lead ].
	value := length = 2
		ifTrue: [ lead bitAnd: 31 ]
		ifFalse: [ length = 3 ifTrue: [ lead bitAnd: 15 ] ifFalse: [ lead bitAnd: 7 ] ].
	index := anOffset + 1.
	[ index < (anOffset + length) and: [ index < aByteArray size ] ] whileTrue: [
		value := (value bitShift: 6) bitOr: ((aByteArray at: index + 1) bitAnd: 63).
		index := index + 1 ].
	^ value
]

{ #category : #'utf-8' }
Scanner class >> isLetterAt: anOffset inBytes: aByteArray [
	"Whether a letter (isLetterCodePoint:) starts at the 0-based offset."
	anOffset >= aByteArray size ifTrue: [ ^ false ].
	^ self isLetterCodePoint: (self codePointAt: anOffset inBytes: aByteArray)
]

{ #category : #positions }
Scanner class >> lineAndColumnOf: anOffset in: aString [
	"The one-based line and column (in characters) of the byte offset anOffset in aString, as an
	Array { line. column } (Span::line_column: CR, LF and CRLF each end a line)."
	^ self lineAndColumnOf: anOffset inBytes: aString asByteArray
]

{ #category : #positions }
Scanner class >> lineAndColumnOf: anOffset inBytes: aByteArray [
	"The one-based line and column of the byte offset in the UTF-8 bytes, as { line. column }."
	| limit var line var column var previous var index |
	limit := anOffset min: aByteArray size.
	line := 1.
	column := 1.
	previous := -1.
	index := 0.
	[ index < limit ] whileTrue: [
		| byte |
		byte := aByteArray at: index + 1.
		(byte = 10 and: [ previous = 13 ]) ifFalse: [
			(byte = 10 or: [ byte = 13 ])
				ifTrue: [ line := line + 1. column := 1 ]
				ifFalse: [ (byte bitAnd: 192) = 128 ifFalse: [ column := column + 1 ] ] ].
		previous := byte.
		index := index + 1 ].
	^ Array with: line with: column
]

{ #category : #positions }
Scanner class >> linesAndColumnsOf: someOffsets in: aString [
	"The { line. column } of each byte offset of someOffsets in aString, in their order, counted in
	one pass over the source whatever that order (mt_syntax::line_columns; slice WS-K78): what the
	tokens of tokensOf: and a method's warnings (BoundaryWarning textsOf:in:) need, where
	lineAndColumnOf:in: for each would count from the start once per offset."
	^ self linesAndColumnsOf: someOffsets inBytes: aString asByteArray
]

{ #category : #positions }
Scanner class >> linesAndColumnsOf: someOffsets inBytes: aByteArray [
	"The { line. column } of each byte offset of someOffsets in the UTF-8 bytes, in their order: the
	offsets taken in increasing order, the count carried on from one to the next
	(lineAndColumnOf:inBytes:'s count, resumed)."
	| answer order var line var column var previous var index |
	answer := Array new: someOffsets size.
	order := (1 to: someOffsets size) asArray sorted: [ :a :b | (someOffsets at: a) <= (someOffsets at: b) ].
	line := 1.
	column := 1.
	previous := -1.
	index := 0.
	order do: [ :each |
		| limit |
		limit := (someOffsets at: each) min: aByteArray size.
		[ index < limit ] whileTrue: [
			| byte |
			byte := aByteArray at: index + 1.
			(byte = 10 and: [ previous = 13 ]) ifFalse: [
				(byte = 10 or: [ byte = 13 ])
					ifTrue: [ line := line + 1. column := 1 ]
					ifFalse: [ (byte bitAnd: 192) = 128 ifFalse: [ column := column + 1 ] ] ].
			previous := byte.
			index := index + 1 ].
		answer at: each put: (Array with: line with: column) ].
	^ answer
]

{ #category : #positions }
Scanner class >> textOf: aString from: aStart to: anEnd [
	"The text of aString between the byte offsets aStart and anEnd (0-based, half-open), clamped
	to the source (Span::slice)."
	| bytes start end |
	bytes := aString asByteArray.
	start := aStart min: bytes size.
	end := (anEnd min: bytes size) max: start.
	^ bytes decodeUtf8From: start + 1 to: end
]

{ #category : #initialization }
Scanner >> setSource: aString [
	source := aString.
	bytes := aString asByteArray.
	size := bytes size.
	position := 0.
	comments := OrderedCollection new
]

{ #category : #accessing }
Scanner >> source [
	^ source
]

{ #category : #accessing }
Scanner >> bytes [
	"The UTF-8 encoding of the source, the bytes the offsets count."
	^ bytes
]

{ #category : #accessing }
Scanner >> size [
	"The number of bytes of the source."
	^ size
]

{ #category : #accessing }
Scanner >> position [
	"The offset of the next byte to scan."
	^ position
]

{ #category : #accessing }
Scanner >> tokenKind [
	"The kind of the token next scanned last (nil before the first next)."
	^ tokenKind
]

{ #category : #accessing }
Scanner >> tokenStart [
	^ tokenStart
]

{ #category : #accessing }
Scanner >> tokenEnd [
	^ tokenEnd
]

{ #category : #accessing }
Scanner >> problem [
	"The lexical error's message when tokenKind is #error."
	^ problem
]

{ #category : #accessing }
Scanner >> comments [
	"The spans of the comments skipped so far, each an Association start -> end, in source order."
	^ comments
]

{ #category : #accessing }
Scanner >> tokenText [
	"The source text the token covers."
	^ self textFrom: tokenStart to: tokenEnd
]

{ #category : #accessing }
Scanner >> textFrom: aStart to: anEnd [
	"The source text between two byte offsets (0-based, half-open)."
	^ bytes decodeUtf8From: aStart + 1 to: anEnd
]

{ #category : #literals }
Scanner >> unquotedFrom: aQuoteOffset to: anEnd [
	"The text of the quoted literal whose opening quote is the byte at aQuoteOffset and whose
	closing quote ends at anEnd (0-based, half-open, a token's span: a string, or a quoted symbol's
	body), '' standing for one quote as parser::unquote resolves it. Without a doubled quote the
	bytes between the quotes are decoded in place, once; with one they are copied once, unquoted
	(unquotedBytesFrom:to:). Either way the time is linear in the literal's length, whatever its
	characters (slice WS-B8.2)."
	| limit first |
	limit := anEnd - 1.
	first := self indexOfByte: 39 from: aQuoteOffset + 1.
	first = limit ifTrue: [ ^ bytes decodeUtf8From: aQuoteOffset + 2 to: limit ].
	^ self unquotedBytesFrom: aQuoteOffset + 1 to: limit
]

{ #category : #literals }
Scanner >> unquotedBytesFrom: aStart to: aLimit [
	"The text of the bytes aStart..aLimit (0-based, half-open) inside a scanned quoted literal,
	where every quote is the first of a doubled pair: the bytes copied once into a ByteBuffer with
	the pair's second quote dropped, then decoded once. The loop sends basicAt: and basicAt:put:
	itself, a third cheaper than at: and at:put:, which send them."
	| buffer var count var index |
	buffer := ByteBuffer new: aLimit - aStart.
	count := 0.
	index := aStart.
	[ index < aLimit ] whileTrue: [
		| byte |
		byte := bytes basicAt: index + 1.
		count := count + 1.
		buffer basicAt: count put: byte.
		index := byte = 39 ifTrue: [ index + 2 ] ifFalse: [ index + 1 ] ].
	^ buffer decodeUtf8From: 1 to: count
]

{ #category : #literals }
Scanner >> symbolBodyFrom: aStart to: anEnd [
	"The name of the symbol token aStart..anEnd (#foo, ##foo, #at:put:, #+, #'quoted'): the leading
	hashes dropped and a quoted body unquoted (unquotedFrom:to:), else the rest decoded once."
	| var after |
	after := aStart.
	[ after < anEnd and: [ (bytes at: after + 1) = 35 ] ] whileTrue: [ after := after + 1 ].
	(after < anEnd and: [ (bytes at: after + 1) = 39 ]) ifTrue: [ ^ self unquotedFrom: after to: anEnd ].
	^ bytes decodeUtf8From: after + 1 to: anEnd
]

{ #category : #accessing }
Scanner >> currentToken [
	"The token next scanned last, as a Token value with its line and column."
	| lineAndColumn |
	lineAndColumn := self lineAndColumnAt: tokenStart.
	^ Token kind: tokenKind start: tokenStart end: tokenEnd line: (lineAndColumn at: 1) column: (lineAndColumn at: 2) text: self tokenText
]

{ #category : #accessing }
Scanner >> tokenParts [
	"The token next scanned last as { kind. start. end. text }: currentToken without its position,
	which tokensOf: counts for all its tokens at once."
	^ Array with: tokenKind with: tokenStart with: tokenEnd with: self tokenText
]

{ #category : #positions }
Scanner >> lineAndColumnAt: anOffset [
	"{ line. column } of a byte offset of the source."
	^ self class lineAndColumnOf: anOffset inBytes: bytes
]

{ #category : #positions }
Scanner >> codePointAt: anOffset [
	^ self class codePointAt: anOffset inBytes: bytes
]

{ #category : #positions }
Scanner >> utf8LengthAt: anOffset [
	^ self class utf8LengthAt: anOffset inBytes: bytes
]

{ #category : #scanning }
Scanner >> next [
	"Scan the next token and answer its kind: tokenKind, tokenStart and tokenEnd describe it
	(Lexer::next_token). At the end of the source the kind is #eof, repeatedly; on a lexical
	error it is #error, with the message in problem and the error's span in the token fields."
	| byte |
	self skipSeparatorsAndComments ifFalse: [ ^ tokenKind ].
	tokenStart := position.
	position >= size ifTrue: [ ^ self token: #eof ].
	byte := bytes at: position + 1.
	((byte >= 97 and: [ byte <= 122 ]) or: [ (byte >= 65 and: [ byte <= 90 ]) or: [ byte = 95 ] ])
		ifTrue: [ ^ self scanIdentifierOrKeyword ].
	byte = 46 ifTrue: [ ^ self single: #period ].
	byte = 58 ifTrue: [
		(self byteAt: position + 1) = 61 ifTrue: [ position := position + 2. ^ self token: #assign ].
		^ self single: #colon ].
	byte = 40 ifTrue: [ ^ self single: #leftParen ].
	byte = 41 ifTrue: [ ^ self single: #rightParen ].
	byte = 91 ifTrue: [ ^ self single: #leftBracket ].
	byte = 93 ifTrue: [ ^ self single: #rightBracket ].
	byte = 94 ifTrue: [ ^ self single: #caret ].
	byte = 39 ifTrue: [ ^ self scanStringFrom: position as: #string ].
	byte = 35 ifTrue: [ ^ self scanHash ].
	byte = 36 ifTrue: [ ^ self scanCharacter ].
	(byte >= 48 and: [ byte <= 57 ]) ifTrue: [ ^ self scanNumber ].
	byte = 59 ifTrue: [ ^ self single: #semicolon ].
	byte = 123 ifTrue: [ ^ self single: #leftBrace ].
	byte = 125 ifTrue: [ ^ self single: #rightBrace ].
	(self binaryLengthAt: position) > 0 ifTrue: [
		self scanBinaryRun.
		^ self token: #binary ].
	(self class isLetterAt: position inBytes: bytes) ifTrue: [ ^ self scanIdentifierOrKeyword ].
	^ self lexicalError: 'unexpected character ' , (self debugCharacterAt: position)
		from: position
		to: position + (self utf8LengthAt: position)
]

{ #category : #private }
Scanner >> byteAt: anOffset [
	"The byte at the 0-based offset, or -1 beyond the end."
	^ anOffset < size ifTrue: [ bytes at: anOffset + 1 ] ifFalse: [ -1 ]
]

{ #category : #private }
Scanner >> single: aKind [
	"A one-byte token."
	position := position + 1.
	^ self token: aKind
]

{ #category : #private }
Scanner >> token: aKind [
	"Close the token at the current position."
	tokenEnd := position.
	tokenKind := aKind.
	^ aKind
]

{ #category : #private }
Scanner >> lexicalError: aString from: aStart to: anEnd [
	"Record a lexical error as the #error token with the span aStart..anEnd."
	problem := aString.
	tokenStart := aStart.
	tokenEnd := anEnd.
	tokenKind := #error.
	^ #error
]

{ #category : #private }
Scanner >> indexOfByte: aByte from: anOffset [
	"The offset of the first occurrence of aByte at or after anOffset, or -1."
	| var index |
	index := anOffset.
	[ index < size ] whileTrue: [
		(bytes at: index + 1) = aByte ifTrue: [ ^ index ].
		index := index + 1 ].
	^ -1
]

{ #category : #private }
Scanner >> skipSeparatorsAndComments [
	"Advance past separators and comments, recording each comment's span; answer false after
	setting the error token when a comment is unterminated."
	[ position < size ] whileTrue: [
		| byte |
		byte := bytes at: position + 1.
		(byte = 32 or: [ byte = 9 or: [ byte = 10 or: [ byte = 13 or: [ byte = 12 or: [ byte = 0 ] ] ] ] ])
			ifTrue: [ position := position + 1 ]
			ifFalse: [
				| close |
				byte = 34 ifFalse: [ ^ true ].
				close := self indexOfByte: 34 from: position + 1.
				close < 0 ifTrue: [
					self lexicalError: 'unterminated comment' from: position to: size.
					^ false ].
				comments add: position -> (close + 1).
				position := close + 1 ] ].
	^ true
]

{ #category : #private }
Scanner >> scanName [
	"Advance over letters, digits and _ (Lexer::scan_name); the ASCII path is inlined, this
	being the scanner's hottest loop."
	[ position < size ] whileTrue: [
		| byte |
		byte := bytes at: position + 1.
		byte < 128
			ifTrue: [
				((byte >= 97 and: [ byte <= 122 ])
					or: [ (byte >= 65 and: [ byte <= 90 ])
					or: [ (byte >= 48 and: [ byte <= 57 ]) or: [ byte = 95 ] ] ]) ifFalse: [ ^ self ].
				position := position + 1 ]
			ifFalse: [
				(self class isLetterCodePoint: (self codePointAt: position)) ifFalse: [ ^ self ].
				position := position + (self utf8LengthAt: position) ] ]
]

{ #category : #accessing }
Scanner >> tokenIs: aString [
	"Whether the current token's text is the ASCII String aString, compared byte by byte without
	decoding the token."
	| length |
	length := tokenEnd - tokenStart.
	length = aString size ifFalse: [ ^ false ].
	1 to: length do: [ :index |
		(bytes at: tokenStart + index) = (aString at: index) codePoint ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #accessing }
Scanner >> textFrom: aStart to: anEnd is: aString [
	"Whether the bytes aStart..anEnd spell the ASCII String aString."
	| length |
	length := anEnd - aStart.
	length = aString size ifFalse: [ ^ false ].
	1 to: length do: [ :index |
		(bytes at: aStart + index) = (aString at: index) codePoint ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #private }
Scanner >> scanIdentifierOrKeyword [
	"A name, or a keyword when a colon not followed by = ends it."
	self scanName.
	((self byteAt: position) = 58 and: [ (self byteAt: position + 1) ~= 61 ]) ifTrue: [
		position := position + 1.
		^ self token: #keyword ].
	^ self token: #identifier
]

{ #category : #private }
Scanner >> binaryLengthAt: anOffset [
	"The byte length of the binary-selector character at the offset, 0 when there is none."
	| byte next |
	anOffset >= size ifTrue: [ ^ 0 ].
	byte := bytes at: anOffset + 1.
	byte < 128 ifTrue: [ ^ (self class isBinaryCodePoint: byte) ifTrue: [ 1 ] ifFalse: [ 0 ] ].
	next := self byteAt: anOffset + 1.
	byte = 194 ifTrue: [ ^ (next = 183 or: [ next = 177 ]) ifTrue: [ 2 ] ifFalse: [ 0 ] ].
	byte = 195 ifTrue: [ ^ (next = 151 or: [ next = 183 ]) ifTrue: [ 2 ] ifFalse: [ 0 ] ].
	^ 0
]

{ #category : #private }
Scanner >> scanBinaryRun [
	"Advance over a maximal run of binary-selector characters."
	| var length |
	length := self binaryLengthAt: position.
	[ length > 0 ] whileTrue: [
		position := position + length.
		length := self binaryLengthAt: position ]
]

{ #category : #private }
Scanner >> scanStringFrom: aQuoteOffset as: aKind [
	"Scan a quoted string whose opening quote is at aQuoteOffset, '' standing for one quote;
	answer aKind, or the error token when the string is unterminated."
	| var scan |
	scan := aQuoteOffset + 1.
	[ | close |
	  close := self indexOfByte: 39 from: scan.
	  close < 0 ifTrue: [ ^ self lexicalError: 'unterminated string literal' from: aQuoteOffset to: size ].
	  scan := close + 1.
	  (self byteAt: scan) = 39 ] whileTrue: [ scan := scan + 1 ].
	position := scan.
	^ self token: aKind
]

{ #category : #private }
Scanner >> scanCharacter [
	"$ followed by any character."
	| length |
	length := self utf8LengthAt: tokenStart + 1.
	length = 0 ifTrue: [ ^ self lexicalError: 'character expected after ''$''' from: tokenStart to: tokenStart + 1 ].
	position := tokenStart + 1 + length.
	^ self token: #character
]

{ #category : #private }
Scanner >> scanHash [
	"A literal introduced by #: #( and #[ after a single hash, a quoted symbol, a binary symbol
	or a symbol of names and colons; repeated hashes (##foo) are accepted (Lexer::scan_hash)."
	| var after byte |
	after := tokenStart + 1.
	[ (self byteAt: after) = 35 ] whileTrue: [ after := after + 1 ].
	byte := self byteAt: after.
	(byte = 40 and: [ after = (tokenStart + 1) ]) ifTrue: [ position := tokenStart + 2. ^ self token: #literalArrayOpen ].
	(byte = 91 and: [ after = (tokenStart + 1) ]) ifTrue: [ position := tokenStart + 2. ^ self token: #byteArrayOpen ].
	byte = 39 ifTrue: [ ^ self scanStringFrom: after as: #symbol ].
	(self binaryLengthAt: after) > 0 ifTrue: [
		position := after.
		self scanBinaryRun.
		^ self token: #symbol ].
	(self class isLetterAt: after inBytes: bytes) | (byte = 95) ifTrue: [
		position := after.
		[ self scanName.
		  (self byteAt: position) = 58 ] whileTrue: [ position := position + 1 ].
		^ self token: #symbol ].
	^ self lexicalError: 'literal expected after ''#''' from: tokenStart to: after
]

{ #category : #private }
Scanner >> scanNumber [
	"A numeric literal (NumberParts), classified as #integer, #float or #scaledDecimal."
	| parts |
	parts := NumberParts scanBytes: bytes from: tokenStart ifInvalid: [ :message :errorStart :errorEnd |
		^ self lexicalError: message from: errorStart to: errorEnd ].
	position := parts end.
	^ self token: parts kind
]

{ #category : #private }
Scanner >> debugCharacterAt: anOffset [
	"The character at the offset as Rust's char Debug prints it: quoted, with control characters
	and the no-break space escaped."
	| codePoint |
	codePoint := self codePointAt: anOffset.
	codePoint = 39 ifTrue: [ ^ '''\''''' ].
	codePoint = 92 ifTrue: [ ^ '''\\''' ].
	codePoint = 9 ifTrue: [ ^ '''\t''' ].
	codePoint = 10 ifTrue: [ ^ '''\n''' ].
	codePoint = 13 ifTrue: [ ^ '''\r''' ].
	(codePoint < 32 or: [ (codePoint between: 127 and: 160) ]) ifTrue: [
		^ '''\u{' , (codePoint printStringBase: 16) asLowercase , '}''' ].
	^ '''' , (Character value: codePoint) asString , ''''
]
