"Where an activation is in its source (spec §28.1; Context >> sourceRange and sourceText, SourcePositions): the expression it evaluates, in a method, in
its blocks and in a doit; the text that each send of a class belongs to; and no position rather than a wrong one."
Class {
	#name : #SourcePositionsTest,
	#superclass : #TestCase,
	#instVars : [ 'kept' ],
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #support }
SourcePositionsTest class >> textOfSenderOf: aContext [
	^ aContext sender sourceText
]

{ #category : #support }
SourcePositionsTest >> here [
	"The text that my sender evaluates."
	^ self class textOfSenderOf: thisContext
]

{ #category : #support }
SourcePositionsTest >> with: first with: second [
	^ second
]

{ #category : #support }
SourcePositionsTest >> ended: anObject [
	^ thisContext
]

{ #category : #support }
SourcePositionsTest >> compiled: aSource kept: anotherSource [
	"A method of mine made of aSource that says it was made of anotherSource."
	^ (MethodCompiler modelFor: aSource in: self class) privateAssembleIn: self class source: anotherSource category: #support
]

{ #category : #tests }
SourcePositionsTest >> testTheExpressionThatIsEvaluated [
	"An argument, a message of a cascade, and the blocks of control messages, which are a part of the method."
	| var text |
	self assert: 'self here' equals: self here.
	self assert: '(self here)' equals: (self here).
	self assert: 'self here' equals: (self with: 3 with: self here).
	self with: 1 with: 2; with: 3 with: (text := self here).
	self assert: 'self here' equals: text.
	1 to: 2 do: [ :i | i = 2 ifTrue: [ text := i printString , self here ] ].
	self assert: '2self here' equals: text.
	self assert: 'here' equals: (self yourself; here)
]

{ #category : #tests }
SourcePositionsTest >> testBlocks [
	"Each block has its own places, one in another too, and what it is called from has its own."
	| inner outer |
	inner := [ :x | [ :y | { x. y. self here } ] ].
	self assert: { 1. 2. 'self here' } equals: ((inner value: 1) value: 2).
	outer := [ :block | { thisContext sourceText. block value. thisContext sender sourceText } ].
	self
		assert: { 'thisContext sourceText'. 'self here'. '(outer value: [ self here ])' }
		equals: (outer value: [ self here ])
]

{ #category : #tests }
SourcePositionsTest >> testTheStackOfAnError [
	"What a handler sees: where the error was signalled, and the expression that led there."
	| texts |
	texts := [ 1 + (#(1 2) at: 5) ] on: SubscriptOutOfBounds do: [ :error |
		| var context found |
		found := OrderedCollection new.
		context := error signalerContext.
		[ context homeMethod methodClass == self class ] whileFalse: [ context := context sender ].
		[ context isNil or: [ found size = 1 ] ] whileFalse: [
			found add: context sourceText.
			context := context sender ].
		found asArray ].
	self assert: { '(#(1 2) at: 5)' } equals: texts
]

{ #category : #tests }
SourcePositionsTest >> testADoit [
	"A doit is a method of its own source, and a block may begin at its first character, and its letters may take more than a byte."
	self assert: 'thisContext sourceText' equals: (Compiler evaluate: 'thisContext sourceText').
	self assert: (1 to: 23) equals: (Compiler evaluate: 'thisContext sourceRange').
	self assert: 'thisContext sourceText' equals: (Compiler evaluate: '[ thisContext sourceText ] value').
	self
		assert: { 'grüße'. 'thisContext sourceText' }
		equals: (Compiler evaluate: '{ ''grüße''. thisContext sourceText }')
]

{ #category : #tests }
SourcePositionsTest >> testEverySendOfAClass [
	"Each send of SourcePositions belongs to a text in which its selector stands, but for those that the compiler makes of other forms."
	| made checked |
	made := #(#== #<= #>= #+ #new: #at:put: #value #value: #with: #with:with: #with:with:with: #with:with:with:with:) asArray.
	checked := OrderedCollection new.
	SourcePositions class selectors do: [ :each | | method |
		method := SourcePositions class >> each.
		(self codesOf: method) do: [ :code |
			Bytecodes instructionsOf: code bytecodes do: [ :pc :decoded |
				(#(#send #superSend) includes: (decoded at: 1)) ifTrue: [ | selector text range |
					selector := code literals at: (decoded at: 2) + 1.
					range := SourcePositions rangeIn: code before: (decoded at: 4).
					text := method sourceCode copyFrom: range first to: range last.
					checked add: selector.
					self assert: ((made includes: selector) or: [ text includesSubstring: (selector asString copyUpTo: $:) ]) ] ] ] ].
	self assert: checked size > 50
]

{ #category : #support }
SourcePositionsTest >> codesOf: aCompiledCode [
	"It and the blocks in it."
	^ (aCompiledCode literals select: [ :each | each isKindOf: CompiledBlock ])
		inject: { aCompiledCode }
		into: [ :all :each | all , (self codesOf: each) ]
]

{ #category : #tests }
SourcePositionsTest >> testNoPositionRatherThanAWrongOne [
	"A method without a source, and one whose source gives another code or none at all."
	| good others |
	good := self compiled: 'foo ^ self bar' kept: 'foo ^ self bar'.
	self assert: (7 to: 14) equals: (SourcePositions rangeIn: good before: good bytecodes size).
	others := { nil. 'foo ^ self baz'. 'foo ^ self bar; bar'. 'foo ^ self bar: 1'. 'bar ^ self bar'. 'foo ^ ('. 'foo ^ unknown bar' }.
	others do: [ :each |
		| method |
		method := self compiled: 'foo ^ self bar' kept: each.
		self assert: nil equals: (SourcePositions rangeIn: method before: method bytecodes size).
		self assert: nil equals: (SourcePositions rangeOf: method) ].
	self assert: nil equals: (SourcePositions rangeIn: good before: 0).
	self assert: (1 to: 14) equals: (SourcePositions rangeOf: good)
]

{ #category : #tests }
SourcePositionsTest >> testTheLineOfALongSource [
	"Cut where it is long, with a little of what is before the expression; the marked part ends with what is shown."
	| source var line |
	source := 'first', (String with: (Character value: 10)), '	  self ', (String new: 300 withAll: $a), ' + (1 / 0) ', (String new: 300 withAll: $b), (String with: (Character value: 10)), 'last'.
	line := SourcePositions lineOf: (318 to: 324) in: source width: 160.
	self assert: { 2. 160. 41. 47 } equals: { line at: 1. (line at: 2) size. line at: 3. line at: 4 }.
	self assert: '(1 / 0)' equals: ((line at: 2) copyFrom: 41 to: 47).
	line := SourcePositions lineOf: (9 to: source size) in: source width: 160.
	self assert: { 2. 160. 1. 160 } equals: { line at: 1. (line at: 2) size. line at: 3. line at: 4 }.
	self assert: { 1. 'first'. 1. 5 } equals: (SourcePositions lineOf: (1 to: source size) in: source width: 160).
	self assert: { 1. 'firs'. 1. 4 } equals: (SourcePositions lineOf: (1 to: 5) in: source width: 4)
]

{ #category : #tests }
SourcePositionsTest >> testSeveralQuestionsWithABound [
	"A method is compiled once, however often it is asked for; and one that is longer than what is left is not."
	| positions method lines |
	method := thisContext method.
	positions := SourcePositions ofCharacters: method sourceCode size.
	lines := (1 to: 3) collect: [ :i | positions lineOf: thisContext width: 200 ifTooLong: [ #tooLong ] ].
	self assert: 1 equals: lines asSet size.
	self assert: 'positions lineOf: thisContext width: 200 ifTooLong: [ #tooLong ]' equals: ((lines first at: 2) copyFrom: (lines first at: 3) to: (lines first at: 4)).
	self assert: #tooLong equals: (self askedOf: positions).
	self deny: #tooLong == (positions lineOf: thisContext width: 200 ifTooLong: [ #tooLong ])
]

{ #category : #support }
SourcePositionsTest >> askedOf: aSourcePositions [
	^ aSourcePositions lineOf: thisContext width: 200 ifTooLong: [ #tooLong ]
]

{ #category : #tests }
SourcePositionsTest >> testAnActivationThatHasEnded [
	"The whole method or block, and not where it was asked last: left by an exception, that is before the expression that failed."
	| context |
	context := self ended: 3.
	self deny: context isLive.
	self assert: (SourcePositionsTest >> #ended:) sourceCode equals: context sourceText.
	self assert: '[ :x | ''ä''. thisContext ]' equals: ([ :x | 'ä'. thisContext ] value: 1) sourceText.
	[ self leftByAnError ] on: ZeroDivide do: [ :error | | var found |
		found := error signalerContext.
		[ found selector == #leftByAnError ] whileFalse: [ found := found sender ].
		self assert: '1 / 0' equals: found sourceText.
		kept := found.
		error return: nil ].
	self deny: kept isLive.
	self assert: (SourcePositionsTest >> #leftByAnError) sourceCode equals: kept sourceText
]

{ #category : #support }
SourcePositionsTest >> leftByAnError [
	kept := thisContext.
	self here.
	^ 1 / 0
]

{ #category : #tests }
SourcePositionsTest >> testTheLineOfAnExpression [
	"Its number, itself without the white space around it, and where the expression is in it; an expression of several lines is marked to the end of the first."
	| text |
	text := 'sum: x' , (String with: (Character value: 10)) , '	^ x + ä size ' , (String with: (Character value: 10)) , '		* 2'.
	self assert: { 1. 'sum: x'. 1. 6 } equals: (SourcePositions lineOf: (1 to: 6) in: text width: 100).
	self assert: { 2. '^ x + ä size'. 7. 12 } equals: (SourcePositions lineOf: (15 to: 20) in: text width: 100).
	self assert: { 2. '^ x + ä size'. 3. 12 } equals: (SourcePositions lineOf: (11 to: text size) in: text width: 100).
	self assert: { 3. '* 2'. 3. 3 } equals: (SourcePositions lineOf: (text size to: text size) in: text width: 100)
]

{ #category : #tests }
SourcePositionsTest >> testInATransactionAndInALentRegion [
	"The answer compiles and changes nothing, and what it makes on the way doesn't lie in a region that is selected."
	| region |
	self assert: 'self here' equals: (Transaction atomic: [ self here ]).
	region := OwnedRegion create.
	self assert: 'self here' equals: (region allocateDuring: [ self here ]).
	self assert: (region allocateDuring: [ TransferUnit define: region. thisContext sourceRange ]) size equals: 23
]
