"I am the recursive-descent parser of the in-image compiler (ADR-021 B.1), the mirror of
mt_syntax::parser: I parse a method definition (parseMethod:) or a doit (parseDoIt:) into a
ProgramNode tree — the permissive grammar of ADR-004 first, the Smalltalk-80 grammar with the
Pharo-era conventions the acceptance corpus needs: brace arrays, #[ ] byte arrays, scaled decimals,
radix floats, || after block parameters, punctuation symbols inside #( ), repeated periods,
statements after ^, ^ inside a brace array, true/false/nil as unary selectors, ##foo and the Unicode
operators. The ManyTalk policy on top of the grammar is PolicyRules', applied to the tree afterwards
(statements after ^, ^ in a brace array, reserved words as selectors, stores into arguments, numbered
primitives, super as a value), so that the parser stays a syntax oracle for Pharo sources.

The grammar, as mt-syntax's crate documentation states it:

	method        = pattern [pragmas] [temporaries] [pragmas] statements
	doit          = [temporaries] statements
	pattern       = identifier | binary-selector identifier | { keyword identifier }+
	pragmas       = { '<' ( identifier | binary-selector literal | { keyword literal }+ ) '>' }
	temporaries   = '|' { declaration } '|'
	declaration   = identifier | 'var' identifier | identifier ':=' primary
	statements    = { statement '.' } [ statement ] [ '.' ]
	statement     = '^' expression | expression
	expression    = identifier ':=' expression | cascade
	cascade       = keyword-expr { ';' message }
	keyword-expr  = binary-expr { keyword binary-expr }
	binary-expr   = unary-expr { binary-selector unary-expr }
	unary-expr    = primary { identifier }
	primary       = identifier | literal | block | '(' expression ')' | '{' statements '}'
	block         = '[' { ':' identifier } [ '|' ] [temporaries] statements ']'

Temporaries carry their ADR-012 form (TemporaryNode): var followed by an identifier inside the bar
is the cell marker (| var | still declares a temporary named var), name := primary an initialised
binding whose initialiser is a primary because the bar has no separators — | x := self foo |
declares x := self and foo, so the parser says what to write (| x := (self foo) |) when the
initialiser is followed by anything but a declaration or the closing bar. A - immediately followed
by a digit is a negative number literal only where a primary is expected (x := -1, 3 - -4); where an
operator is expected it is binary minus (3-4, x-1, 3 -4), as Pharo's scanner and parser decide.

I stream the Scanner's tokens with one token of lookahead (needed for identifier := and for
fusing - with a number), keeping both as plain state so that parsing allocates nothing per token; a
lexical error in the lookahead is signalled when the parser reaches that token, as the Rust parser
holds it. A string's or a symbol's value is decoded from the scanner's bytes, never unquoted from
the token's decoded text by index, so that a literal costs time linear in its length whatever its
characters (slice WS-B8.2). Every error is a ParseError with the Rust parser's message and span,
and never a panic: an unexpected token names what was expected and what was found.

A source nests at most mostLevels levels, and mostBlocks blocks one in another (ADR-004's amendment on
nesting). I count them as the Rust parser does and refuse what it refuses, at the same place, although my
own activations need no such bound: a method that I accepted and the build refused would be saved and
never read again."
Class {
	#name : #Parser,
	#superclass : #IdentityObject,
	#instVars : [ 'scanner', 'source', 'kind', 'start', 'end', 'peekKind', 'peekStart', 'peekEnd', 'peekProblem', 'lastStart', 'lastEnd', 'selectorStart', 'open', 'openBlocks', 'levels', 'tooDeep' ],
	#category : 'Kernel-Compiler'
}

{ #category : #parsing }
Parser class >> parseMethod: aString [
	"The MethodNode of a method definition: pattern, pragmas, temporaries and statements
	(mt_syntax::parse_method); a ParseError names the first syntax error."
	^ (self on: aString) method
]

{ #category : #parsing }
Parser class >> parseDoIt: aString [
	"The DoItNode of an expression sequence: optional temporaries, then statements including ^
	returns (mt_syntax::parse_doit)."
	^ (self on: aString) doit
]

{ #category : #parsing }
Parser class >> parseExpressions: aString [
	"The statements of a doit alone, an Array (mt_syntax::parse_expressions)."
	^ (self parseDoIt: aString) statements
]

{ #category : #'instance creation' }
Parser class >> on: aString [
	"A parser positioned at the first token of aString; a lexical error at that token is
	signalled at once (Parser::new)."
	^ self new setSource: aString
]

{ #category : #constants }
Parser class >> mostLevels [
	"The most levels that a source nests (mt_syntax::nesting's MOST_LEVELS)."
	^ 32768
]

{ #category : #constants }
Parser class >> mostBlocks [
	"The most blocks that nest one in another (mt_syntax::nesting's MOST_BLOCKS)."
	^ 4096
]

{ #category : #initialization }
Parser >> setSource: aString [
	source := aString.
	scanner := Scanner on: aString.
	lastStart := 0.
	lastEnd := 0.
	selectorStart := 0.
	open := 0.
	openBlocks := 0.
	levels := 0.
	tooDeep := false.
	kind := scanner next.
	start := scanner tokenStart.
	end := scanner tokenEnd.
	kind == #error ifTrue: [ ^ self parseError: scanner problem from: start to: end ].
	self readPeek
]

{ #category : #accessing }
Parser >> source [
	^ source
]

{ #category : #'token access' }
Parser >> readPeek [
	"Scan the lookahead token; a lexical error there is kept for the advance that reaches it."
	peekKind := scanner next.
	peekStart := scanner tokenStart.
	peekEnd := scanner tokenEnd.
	peekKind == #error ifTrue: [ peekProblem := scanner problem ]
]

{ #category : #'token access' }
Parser >> advance [
	"Consume the current token (its span stays in lastStart and lastEnd) and make the lookahead
	current; a lexical error held in the lookahead is signalled now (Parser::advance)."
	peekKind == #error ifTrue: [ ^ self parseError: peekProblem from: peekStart to: peekEnd ].
	lastStart := start.
	lastEnd := end.
	kind := peekKind.
	start := peekStart.
	end := peekEnd.
	self readPeek
]

{ #category : #'token access' }
Parser >> text [
	"The current token's text."
	^ scanner textFrom: start to: end
]

{ #category : #'token access' }
Parser >> lastText [
	"The text of the token consumed last."
	^ scanner textFrom: lastStart to: lastEnd
]

{ #category : #'token access' }
Parser >> at: aKind [
	^ kind == aKind
]

{ #category : #'token access' }
Parser >> atBinary: aString [
	^ kind == #binary and: [ scanner textFrom: start to: end is: aString ]
]

{ #category : #'token access' }
Parser >> atCascadeSelector [
	"Whether the current token is an identifier usable as a cascade message selector: any
	identifier but the literal words (after a primary, x true is a unary send)."
	^ kind == #identifier and: [ (Scanner isLiteralWord: self text) not ]
]

{ #category : #'token access' }
Parser >> atNegativeNumber [
	"Whether the current token is a lone - immediately followed by a number."
	^ (self atBinary: '-')
		and: [ (peekKind == #integer or: [ peekKind == #float or: [ peekKind == #scaledDecimal ] ])
		and: [ peekStart = end ] ]
]

{ #category : #errors }
Parser >> parseError: aString from: aStart to: anEnd [
	"Signal a ParseError about the bytes aStart..anEnd of the source."
	^ (ParseError problem: aString start: aStart end: anEnd in: source) signal
]

{ #category : #errors }
Parser >> parseError: aString [
	"Signal a ParseError at the current token."
	^ self parseError: aString from: start to: end
]

{ #category : #nesting }
Parser >> refuseNesting: aString from: aStart to: anEnd [
	tooDeep := true.
	^ self parseError: 'nested too deep: more than ' , aString from: aStart to: anEnd
]

{ #category : #nesting }
Parser >> refuseLevels [
	^ self refuseNesting: self class mostLevels printString , ' levels' from: start to: end
]

{ #category : #nesting }
Parser >> descend [
	"An expression, an initialiser or a literal array begins; open counts back when it is complete
	(Parser::descend)."
	open := open + 1.
	open > self class mostLevels ifTrue: [ ^ self refuseLevels ]
]

{ #category : #nesting }
Parser >> nodeOver: anInteger [
	"A node over parts whose greatest height is anInteger: levels is the height of what was parsed
	last (Parser::node_over)."
	levels := anInteger + 1.
	levels > self class mostLevels ifTrue: [ ^ self refuseLevels ]
]

{ #category : #errors }
Parser >> describe [
	"The current token for a message: identifier 'x', keyword 'at:', binary selector '+', number
	'3', string literal, symbol '#foo', character literal '$a', end of input, or the token's text in
	quotes (Parser::describe)."
	kind == #identifier ifTrue: [ ^ 'identifier ''' , self text , '''' ].
	kind == #keyword ifTrue: [ ^ 'keyword ''' , self text , '''' ].
	kind == #binary ifTrue: [ ^ 'binary selector ''' , self text , '''' ].
	(kind == #integer or: [ kind == #float or: [ kind == #scaledDecimal ] ]) ifTrue: [ ^ 'number ''' , self text , '''' ].
	kind == #string ifTrue: [ ^ 'string literal' ].
	kind == #symbol ifTrue: [ ^ 'symbol ''' , self text , '''' ].
	kind == #character ifTrue: [ ^ 'character literal ''' , self text , '''' ].
	kind == #eof ifTrue: [ ^ 'end of input' ].
	^ '''' , self text , ''''
]

{ #category : #errors }
Parser >> positionOf: anOffset [
	"'line L, column C' of a byte offset, for the messages naming an opening bracket."
	| lineAndColumn |
	lineAndColumn := scanner lineAndColumnAt: anOffset.
	^ 'line ' , (lineAndColumn at: 1) printString , ', column ' , (lineAndColumn at: 2) printString
]

{ #category : #'top level' }
Parser >> method [
	"pattern [pragmas] [temporaries] [pragmas] statements, up to the end of the source."
	| methodStart pattern pragmasBefore temporaries pragmasAfter statements |
	methodStart := start.
	pattern := self pattern.
	pragmasBefore := self pragmas.
	temporaries := self temporaries.
	pragmasAfter := self pragmas.
	statements := self statementsUntil: #eof.
	^ MethodNode
		selector: (pattern at: 1)
		arguments: (pattern at: 2)
		pragmas: pragmasBefore , pragmasAfter
		body: (self sequenceOf: temporaries statements: statements)
		comments: scanner comments asArray
		source: source
		start: methodStart
		end: lastEnd
]

{ #category : #'top level' }
Parser >> doit [
	"[temporaries] statements, up to the end of the source."
	| doitStart temporaries statements |
	doitStart := start.
	temporaries := self temporaries.
	statements := self statementsUntil: #eof.
	^ DoItNode
		body: (self sequenceOf: temporaries statements: statements)
		comments: scanner comments asArray
		source: source
		start: doitStart
		end: lastEnd
]

{ #category : #'top level' }
Parser >> sequenceOf: temporaries statements: statements [
	"A SequenceNode over the Arrays, spanning the first declaration or statement to the end of
	the last token consumed."
	| sequenceStart |
	sequenceStart := temporaries isEmpty
		ifTrue: [ statements isEmpty ifTrue: [ lastEnd ] ifFalse: [ statements first start ] ]
		ifFalse: [ temporaries first start ].
	^ SequenceNode temporaries: temporaries statements: statements start: sequenceStart end: lastEnd
]

{ #category : #'top level' }
Parser >> pattern [
	"The method pattern: { selector. arguments }."
	kind == #identifier ifTrue: [
		| selector |
		selector := self text asSymbol.
		self advance.
		^ Array with: selector with: #() ].
	kind == #binary ifTrue: [
		| selector argument |
		selector := self text asSymbol.
		self advance.
		argument := self variableName: 'argument name'.
		^ Array with: selector with: (Array with: argument) ].
	kind == #keyword ifTrue: [
		| selector arguments |
		selector := StringBuilder new.
		arguments := OrderedCollection new.
		[ kind == #keyword ] whileTrue: [
			selector nextPutAll: self text.
			self advance.
			arguments add: (self variableName: 'argument name') ].
		^ Array with: selector contents asSymbol with: arguments asArray ].
	^ self parseError: 'method pattern expected, found ' , self describe
]

{ #category : #declarations }
Parser >> variableName: what [
	"An identifier that declares a variable, as a VariableNode; reserved words are rejected."
	| name node |
	kind == #identifier ifFalse: [ ^ self parseError: what , ' expected, found ' , self describe ].
	name := self text.
	(Scanner isReservedWord: name) ifTrue: [
		^ self parseError: 'reserved word ''' , name , ''' cannot be used as ' , what ].
	node := VariableNode name: name asSymbol start: start end: end.
	self advance.
	^ node
]

{ #category : #declarations }
Parser >> pragmas [
	"The pragmas at the current position, an Array (possibly empty)."
	| pragmas |
	pragmas := OrderedCollection new.
	[ self atBinary: '<' ] whileTrue: [ pragmas add: self pragma ].
	^ pragmas asArray
]

{ #category : #declarations }
Parser >> pragma [
	"<selector literal ...> : a unary selector, keyword parts each with a literal, or a binary
	selector with one literal."
	| openStart arguments selector |
	openStart := start.
	self advance.
	arguments := OrderedCollection new.
	selector := kind == #identifier
		ifTrue: [
			[ :name | self advance. name ] value: self text asSymbol ]
		ifFalse: [
			kind == #keyword
				ifTrue: [
					| primitive parts |
					primitive := self text = 'primitive:'.
					parts := StringBuilder new.
					[ kind == #keyword ] whileTrue: [
						parts nextPutAll: self text.
						self advance.
						arguments add: (self pragmaArgumentAllowingIdentifier: primitive) ].
					parts contents asSymbol ]
				ifFalse: [
					(kind == #binary and: [ (self atBinary: '>') not ])
						ifTrue: [
							[ :name | self advance. arguments add: (self pragmaArgumentAllowingIdentifier: false). name ] value: self text asSymbol ]
						ifFalse: [ self parseError: 'pragma selector expected after ''<'', found ' , self describe ] ] ].
	(self atBinary: '>') ifFalse: [ ^ self parseError: '''>'' expected to close pragma, found ' , self describe ].
	self advance.
	^ PragmaNode selector: selector arguments: arguments asArray start: openStart end: lastEnd
]

{ #category : #declarations }
Parser >> pragmaArgumentAllowingIdentifier: aBoolean [
	"A pragma argument is a literal; a primitive: pragma also takes bare identifiers
	(<primitive: 72 error: ec>), recorded as symbols."
	| literal |
	(aBoolean and: [ kind == #identifier and: [ (Scanner isLiteralWord: self text) not ] ]) ifTrue: [
		| node |
		node := LiteralNode kind: #symbol value: self text asSymbol start: start end: end.
		self advance.
		^ node ].
	literal := [ self literal ] on: ParseError do: [ :error |
		tooDeep ifTrue: [ error pass ].
		error return: nil ].
	literal isNil ifTrue: [ ^ self parseError: 'literal expected as pragma argument, found ' , self describe ].
	^ literal
]

{ #category : #declarations }
Parser >> temporaries [
	"| a b | (or ||) if present, as an Array of TemporaryNodes."
	levels := 0.
	(self atBinary: '||') ifTrue: [
		self advance.
		^ #() ].
	(self atBinary: '|') ifFalse: [ ^ #() ].
	self advance.
	^ self temporariesAfterBar
]

{ #category : #declarations }
Parser >> temporariesAfterBar [
	"The declarations and closing bar of a temporaries list whose opening bar is consumed
	(ADR-012 §1): x, var x and x := primary."
	| temporaries var height |
	temporaries := OrderedCollection new.
	height := 0.
	[ kind == #identifier ] whileTrue: [
		| declaration |
		declaration := self temporary.
		declaration isInitialised ifTrue: [ height := height max: levels ].
		temporaries add: declaration.
		(declaration isInitialised and: [ kind ~~ #identifier and: [ (self atBinary: '|') not ] ]) ifTrue: [
			^ self parseError: '''|'' or a declaration expected after the initialiser, found ' , self describe , ': an initialiser is a literal, a variable, a block or a parenthesised expression (write `| x := (a foo: b) |`)' ] ].
	(self atBinary: '|') ifFalse: [ ^ self parseError: '''|'' expected to close temporaries, found ' , self describe ].
	self advance.
	levels := height.
	^ temporaries asArray
]

{ #category : #declarations }
Parser >> temporary [
	"One declaration of a temporaries list; the current token is an identifier. var is a marker
	only when an identifier follows it inside the bar."
	| declarationStart |
	declarationStart := start.
	(self text = 'var' and: [ peekKind == #identifier ]) ifTrue: [
		| variable |
		self advance.
		variable := self variableName: 'temporary name after ''var'''.
		kind == #assign ifTrue: [
			^ self parseError: 'a ''var'' cell takes no initialiser: declare `| var ' , variable name asString , ' |` and assign it in a statement' ].
		^ TemporaryNode variable: variable form: #cell initialiser: nil start: declarationStart end: variable end ].
	[ :variable |
		kind == #assign ifFalse: [ ^ TemporaryNode plain: variable ].
		self advance.
		self descend.
		[ :initialiser |
			open := open - 1.
			^ TemporaryNode variable: variable form: #initialised initialiser: initialiser start: declarationStart end: initialiser end ] value: self primary ] value: (self variableName: 'temporary name')
]

{ #category : #statements }
Parser >> statementsUntil: aCloser [
	"Statements up to the closing token kind (not consumed) or the end of input, an Array."
	| statements var height |
	statements := OrderedCollection new.
	height := 0.
	self skipPeriods.
	[ kind ~~ aCloser and: [ kind ~~ #eof ] ] whileTrue: [
		| statement |
		statement := self statement.
		height := height max: levels.
		statements add: statement.
		kind == #period
			ifTrue: [ self skipPeriods ]
			ifFalse: [
				(kind ~~ aCloser and: [ kind ~~ #eof ]) ifTrue: [
					^ self unexpectedAfterStatement: statement closer: aCloser ] ] ].
	levels := height.
	^ statements asArray
]

{ #category : #statements }
Parser >> skipPeriods [
	[ kind == #period ] whileTrue: [ self advance ]
]

{ #category : #statements }
Parser >> unexpectedAfterStatement: aStatement closer: aCloser [
	"The error after a statement that is not followed by a period or the closer."
	| expected |
	expected := aCloser == #rightBracket
		ifTrue: [ '''.'' or '']''' ]
		ifFalse: [ aCloser == #rightBrace ifTrue: [ '''.'' or ''}''' ] ifFalse: [ '''.'' or end of input' ] ].
	(kind == #rightParen or: [ kind == #rightBracket or: [ kind == #rightBrace ] ]) ifTrue: [
		^ self parseError: 'unmatched ' , self describe ].
	kind == #assign ifTrue: [
		^ self parseError: 'invalid assignment target: only a variable can be assigned to' from: aStatement start to: aStatement end ].
	^ self parseError: 'expected ' , expected , ' after statement, found ' , self describe
]

{ #category : #statements }
Parser >> statement [
	"^ expression, or an expression."
	kind == #caret ifTrue: [
		| caretStart value |
		caretStart := start.
		self advance.
		value := self expression.
		^ ReturnNode value: value start: caretStart end: value end ].
	^ self expression
]

{ #category : #expressions }
Parser >> expression [
	| expression |
	self descend.
	expression := self assignment.
	open := open - 1.
	^ expression
]

{ #category : #expressions }
Parser >> assignment [
	"Assignment level: identifier := expression, or a cascade."
	| expression |
	(kind == #identifier and: [ peekKind == #assign ]) ifTrue: [
		| name targetStart targetEnd value |
		name := self text asSymbol.
		(Scanner isReservedWord: name) ifTrue: [ ^ self parseError: 'cannot assign to reserved word ''' , name asString , '''' ].
		targetStart := start.
		targetEnd := end.
		self advance.
		self advance.
		value := self expression.
		self nodeOver: levels.
		^ AssignmentNode
			variable: (VariableNode name: name start: targetStart end: targetEnd)
			value: value
			start: targetStart
			end: value end ].
	kind == #assign ifTrue: [ ^ self parseError: 'variable expected before '':=''' ].
	expression := self cascade.
	kind == #assign ifTrue: [
		^ self parseError: 'invalid assignment target: only a variable can be assigned to' from: expression start to: expression end ].
	^ expression
]

{ #category : #expressions }
Parser >> cascade [
	"A keyword expression, continued by ; messages into a CascadeNode."
	| first messages var cascadeEnd var height |
	first := self keywordMessage.
	kind == #semicolon ifFalse: [ ^ first ].
	first isSendNode ifFalse: [
		^ self parseError: 'cascade receiver must be a message send' from: first start to: first end ].
	messages := OrderedCollection new.
	messages add: (SendNode receiver: nil selector: first selector arguments: first arguments kind: first kind start: selectorStart end: first end).
	cascadeEnd := first end.
	height := levels.
	[ kind == #semicolon ] whileTrue: [
		| message |
		self advance.
		message := self cascadeMessage.
		messages add: message.
		height := height max: levels.
		cascadeEnd := cascadeEnd max: message end ].
	self nodeOver: height.
	^ CascadeNode receiver: first receiver messages: messages asArray start: first receiver start end: cascadeEnd
]

{ #category : #expressions }
Parser >> cascadeMessage [
	"One message after a ; : unary, binary or keyword, as a SendNode without a receiver."
	| messageStart |
	messageStart := start.
	self atCascadeSelector ifTrue: [
		| selector |
		selector := self text asSymbol.
		self advance.
		levels := 0.
		^ SendNode receiver: nil selector: selector arguments: #() kind: #unary start: messageStart end: lastEnd ].
	kind == #binary ifTrue: [
		| selector argument |
		selector := self text asSymbol.
		self advance.
		argument := self unaryMessage.
		^ SendNode receiver: nil selector: selector arguments: (Array with: argument) kind: #binary start: messageStart end: argument end ].
	kind == #keyword ifTrue: [
		| parts |
		parts := self keywordParts.
		^ SendNode receiver: nil selector: (parts at: 1) arguments: (parts at: 2) kind: #keyword start: messageStart end: lastEnd ].
	^ self parseError: 'message expected after '';'' in cascade, found ' , self describe
]

{ #category : #expressions }
Parser >> keywordParts [
	"kw: arg kw: arg ... (at least one part) as { selector. arguments }."
	| selector arguments var height |
	selector := StringBuilder new.
	arguments := OrderedCollection new.
	height := 0.
	[ kind == #keyword ] whileTrue: [
		selector nextPutAll: self text.
		self advance.
		arguments add: self binaryMessage.
		height := height max: levels ].
	levels := height.
	^ Array with: selector contents asSymbol with: arguments asArray
]

{ #category : #expressions }
Parser >> keywordMessage [
	| receiver receiverLevels keywordStart parts |
	receiver := self binaryMessage.
	kind == #keyword ifFalse: [ ^ receiver ].
	receiverLevels := levels.
	keywordStart := start.
	parts := self keywordParts.
	self nodeOver: (receiverLevels max: levels).
	selectorStart := keywordStart.
	^ SendNode receiver: receiver selector: (parts at: 1) arguments: (parts at: 2) kind: #keyword start: receiver start end: lastEnd
]

{ #category : #expressions }
Parser >> binaryMessage [
	| var left |
	left := self unaryMessage.
	[ kind == #binary ] whileTrue: [
		| operatorStart selector leftLevels right |
		operatorStart := start.
		selector := self text asSymbol.
		self advance.
		leftLevels := levels.
		right := self unaryMessage.
		self nodeOver: (leftLevels max: levels).
		selectorStart := operatorStart.
		left := SendNode receiver: left selector: selector arguments: (Array with: right) kind: #binary start: left start end: right end ].
	^ left
]

{ #category : #expressions }
Parser >> unaryMessage [
	| var receiver |
	receiver := self primary.
	[ kind == #identifier ] whileTrue: [
		| unaryStart selector |
		unaryStart := start.
		selector := self text asSymbol.
		self advance.
		self nodeOver: levels.
		selectorStart := unaryStart.
		receiver := SendNode receiver: receiver selector: selector arguments: #() kind: #unary start: receiver start end: lastEnd ].
	^ receiver
]

{ #category : #expressions }
Parser >> primary [
	"A variable, a literal, a negative number, a parenthesised expression, a block or a brace
	array."
	kind == #identifier ifTrue: [
		| name |
		name := self text asSymbol.
		(Scanner isLiteralWord: name) ifTrue: [ ^ self literal ].
		[ :node | self advance. levels := 1. ^ node ] value: (VariableNode name: name start: start end: end) ].
	(kind == #integer or: [ kind == #float or: [ kind == #scaledDecimal or: [ kind == #string or: [
		kind == #symbol or: [ kind == #character or: [ kind == #literalArrayOpen or: [ kind == #byteArrayOpen ] ] ] ] ] ] ])
		ifTrue: [ ^ self literal ].
	(kind == #binary and: [ self atNegativeNumber ]) ifTrue: [ ^ self literal ].
	kind == #leftParen ifTrue: [
		| openStart inner |
		openStart := start.
		self advance.
		inner := self expression.
		kind == #rightParen ifFalse: [
			^ self parseError: ''')'' expected to close parenthesis opened at ' , (self positionOf: openStart) , ', found ' , self describe ].
		self advance.
		inner setStart: openStart end: lastEnd.
		^ inner ].
	kind == #leftBracket ifTrue: [ ^ self block ].
	kind == #leftBrace ifTrue: [ ^ self braceArray ].
	kind == #colon ifTrue: [ ^ self parseError: 'unexpected '':'' — block parameters are only allowed at the start of a block' ].
	kind == #caret ifTrue: [ ^ self parseError: 'unexpected ''^'' — a return must start a statement' ].
	^ self parseError: 'expression expected, found ' , self describe
]

{ #category : #expressions }
Parser >> block [
	"[ :a :b | | t | statements ]; || after the parameters opens the temporaries."
	| openStart arguments temporaries declared statements |
	openStart := start.
	self advance.
	openBlocks := openBlocks + 1.
	openBlocks > self class mostBlocks ifTrue: [
		^ self refuseNesting: self class mostBlocks printString , ' blocks' from: lastStart to: lastEnd ].
	levels := 0.
	arguments := OrderedCollection new.
	[ kind == #colon ] whileTrue: [
		self advance.
		arguments add: (self variableName: 'block parameter name') ].
	temporaries := arguments isEmpty
		ifTrue: [ self temporaries ]
		ifFalse: [
			(self atBinary: '|')
				ifTrue: [ self advance. self temporaries ]
				ifFalse: [
					(self atBinary: '||')
						ifTrue: [ self advance. self temporariesAfterBar ]
						ifFalse: [
							kind == #rightBracket
								ifTrue: [ #() ]
								ifFalse: [ self parseError: '''|'' expected after block parameters, found ' , self describe ] ] ] ].
	declared := levels.
	statements := self statementsUntil: #rightBracket.
	self nodeOver: (declared max: levels).
	openBlocks := openBlocks - 1.
	kind == #rightBracket ifFalse: [
		^ self parseError: ''']'' expected to close block opened at ' , (self positionOf: openStart) , ', found ' , self describe ].
	self advance.
	^ BlockNode arguments: arguments asArray body: (self sequenceOf: temporaries statements: statements) start: openStart end: lastEnd
]

{ #category : #expressions }
Parser >> braceArray [
	"{ e1. e2 }: the elements are statements (a ^ is accepted here for PolicyRules to reject)."
	| openStart statements |
	openStart := start.
	self advance.
	statements := self statementsUntil: #rightBrace.
	self nodeOver: levels.
	kind == #rightBrace ifFalse: [
		^ self parseError: '''}'' expected to close brace array opened at ' , (self positionOf: openStart) , ', found ' , self describe ].
	self advance.
	^ BraceArrayNode elements: statements start: openStart end: lastEnd
]

{ #category : #literals }
Parser >> literal [
	"One literal: a number (negative numbers fused from a - and an adjacent number), a string, a
	symbol, a character, a literal array, a byte array, or nil, true and false. A string's and a
	symbol's value is the Scanner's, built from the source's bytes in time linear in the literal's
	length (Scanner unquotedFrom:to:, symbolBodyFrom:to:; slice WS-B8.2)."
	levels := 1.
	(kind == #integer or: [ kind == #float or: [ kind == #scaledDecimal ] ]) ifTrue: [
		| text literalStart literalEnd |
		text := self text.
		literalStart := start.
		literalEnd := end.
		self advance.
		^ self numberLiteral: text start: literalStart end: literalEnd ].
	(kind == #binary and: [ self atNegativeNumber ]) ifTrue: [
		| minusStart |
		minusStart := start.
		self advance.
		self advance.
		^ self numberLiteral: (scanner textFrom: minusStart to: lastEnd) start: minusStart end: lastEnd ].
	kind == #string ifTrue: [
		| node |
		node := LiteralNode kind: #string value: (scanner unquotedFrom: start to: end) start: start end: end.
		self advance.
		^ node ].
	kind == #symbol ifTrue: [
		| node |
		node := LiteralNode kind: #symbol value: (scanner symbolBodyFrom: start to: end) asSymbol start: start end: end.
		self advance.
		^ node ].
	kind == #character ifTrue: [
		| node |
		node := LiteralNode kind: #character value: (Character value: (scanner codePointAt: start + 1)) start: start end: end.
		self advance.
		^ node ].
	kind == #literalArrayOpen ifTrue: [ ^ self literalArray ].
	kind == #byteArrayOpen ifTrue: [ ^ self byteArray ].
	(kind == #identifier and: [ Scanner isLiteralWord: self text ]) ifTrue: [
		| word node |
		word := self text asSymbol.
		node := LiteralNode
			kind: word
			value: (word == #true ifTrue: [ true ] ifFalse: [ word == #false ifTrue: [ false ] ifFalse: [ nil ] ])
			start: start
			end: end.
		self advance.
		^ node ].
	^ self parseError: 'literal expected, found ' , self describe
]

{ #category : #literals }
Parser >> numberLiteral: aString start: aStart end: anEnd [
	"The LiteralNode of a numeric literal's text (NumberParts::parse): an Integer, a Float or a
	ScaledDecimal (nil for a scaled decimal the back end refuses)."
	| parts literalKind |
	parts := NumberParts parse: aString.
	parts isNil ifTrue: [ ^ self parseError: 'invalid number ''' , aString , '''' from: aStart to: anEnd ].
	literalKind := parts kind.
	literalKind == #integer ifTrue: [ ^ LiteralNode kind: #integer value: parts integerValue text: aString start: aStart end: anEnd ].
	literalKind == #float ifTrue: [ ^ LiteralNode kind: #float value: parts floatValue text: aString start: aStart end: anEnd ].
	^ LiteralNode kind: #scaledDecimal value: parts scaledDecimalValue text: aString start: aStart end: anEnd
]

{ #category : #literals }
Parser >> literalArray [
	"#( ... ) or a nested ( ... ); the opening token is current (Parser::literal_array)."
	| openStart elements var height |
	openStart := start.
	self advance.
	self descend.
	elements := OrderedCollection new.
	height := 0.
	[ true ] whileTrue: [
		kind == #rightParen ifTrue: [
			self advance.
			self nodeOver: height.
			open := open - 1.
			^ LiteralArrayNode elements: elements asArray start: openStart end: lastEnd ].
		kind == #eof ifTrue: [
			^ self parseError: ''')'' expected to close literal array opened at ' , (self positionOf: openStart) ].
		kind == #leftParen
			ifTrue: [ elements add: self literalArray. height := height max: levels ]
			ifFalse: [
				(kind == #identifier and: [ (Scanner isLiteralWord: self text) not ])
					ifTrue: [ elements add: self symbolElement ]
					ifFalse: [
						kind == #keyword
							ifTrue: [ elements add: self keywordSymbolElement ]
							ifFalse: [
								(kind == #binary and: [ self atNegativeNumber not ])
									ifTrue: [ elements add: self symbolElement ]
									ifFalse: [
										(self isPunctuationKind: kind)
											ifTrue: [ elements add: self symbolElement ]
											ifFalse: [ elements add: self literal. height := height max: levels ] ] ] ] ] ]
]

{ #category : #literals }
Parser >> isPunctuationKind: aKind [
	"The tokens that become symbols inside a literal array (Pharo's tolerance for FFI
	descriptors): . ; ^ : := [ ] { }."
	^ aKind == #period or: [ aKind == #semicolon or: [ aKind == #caret or: [ aKind == #colon or: [
		aKind == #assign or: [ aKind == #leftBracket or: [ aKind == #rightBracket or: [
		aKind == #leftBrace or: [ aKind == #rightBrace ] ] ] ] ] ] ] ]
]

{ #category : #literals }
Parser >> symbolElement [
	"The current token's text as a #symbol literal element."
	| node |
	node := LiteralNode kind: #symbol value: self text asSymbol start: start end: end.
	self advance.
	^ node
]

{ #category : #literals }
Parser >> keywordSymbolElement [
	"#(at:put: a:b): adjacent keyword parts and a trailing identifier form one symbol."
	| elementStart name var partEnd var more |
	elementStart := start.
	name := StringBuilder new.
	name nextPutAll: self text.
	partEnd := end.
	self advance.
	more := true.
	[ more and: [ (kind == #keyword or: [ kind == #identifier ]) and: [ start = partEnd ] ] ] whileTrue: [
		name nextPutAll: self text.
		partEnd := end.
		more := kind == #keyword.
		self advance ].
	^ LiteralNode kind: #symbol value: name contents asSymbol start: elementStart end: partEnd
]

{ #category : #literals }
Parser >> byteArray [
	"#[ ... ]: integers between 0 and 255; the opening token is current."
	| openStart bytes |
	openStart := start.
	self advance.
	bytes := OrderedCollection new.
	[ true ] whileTrue: [
		kind == #rightBracket ifTrue: [
			self advance.
			^ LiteralNode kind: #byteArray value: (ByteArray withAll: bytes) start: openStart end: lastEnd ].
		kind == #integer
			ifTrue: [
				| parts value |
				parts := NumberParts parse: self text.
				value := parts isNil ifTrue: [ nil ] ifFalse: [ parts integerValue ].
				(value notNil and: [ value between: 0 and: 255 ]) ifFalse: [
					^ self parseError: 'byte array elements must be integers between 0 and 255, found ''' , self text , '''' ].
				bytes add: value.
				self advance ]
			ifFalse: [
				kind == #eof ifTrue: [
					^ self parseError: ''']'' expected to close byte array opened at ' , (self positionOf: openStart) ].
				^ self parseError: 'byte array elements must be integers between 0 and 255, found ' , self describe ] ]
]
