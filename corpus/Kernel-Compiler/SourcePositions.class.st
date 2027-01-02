"Where in its source a method is (spec §28.1): the expression to which an instruction belongs. A CompiledMethod keeps no such table, and an image has none.
Who asks has the method compiled again from its own source, with the positions recorded (PositionedGenerator), at the price of one compilation for each
question. Rather no position than a wrong one: I answer nil where the method has no source, where its source doesn't compile any more, and where the
compiler's code isn't what the method has, byte for byte and literal for literal (Recompiler class >> compare:with:). So it is for a method that another
version has compiled, for one that was assembled, and where a class that it names is not there any more.

An instance tells the lines of a whole stack (ofCharacters:). It has each method compiled once, however often it stands there, and only as many as its bound
of characters allows."
Class {
	#name : #SourcePositions,
	#superclass : #IdentityObject,
	#instVars : [ 'methods', 'charactersLeft' ],
	#category : 'Kernel-Compiler'
}

{ #category : #asking }
SourcePositions class >> rangeIn: aCompiledCode before: aPc [
	"The characters of the method's sourceCode, an Interval, of the expression whose instruction ends at aPc in the method or the block aCompiledCode:
	the one that a context with this pc is evaluating. nil where nobody can tell."
	^ AllocationDomain workingDuring: [ self privateRangeIn: aCompiledCode before: aPc ]
]

{ #category : #asking }
SourcePositions class >> rangeOf: aCompiledCode [
	"The characters that the whole method or block aCompiledCode has in the method's sourceCode, an Interval. nil where the source isn't the code's."
	^ AllocationDomain workingDuring: [
		(self entryOf: aCompiledCode) ifNotNil: [ :entry |
			self charactersOf: (self methodOf: aCompiledCode) sourceCode from: (entry at: 3) to: (entry at: 4) ] ]
]

{ #category : #asking }
SourcePositions class >> indexOf: aSymbol in: aCompiledCode before: aPc [
	"The index, from 1, of the argument or temporary that aSymbol means at aPc, where blocks that are merged into the code have several of the name: that of
	the innermost of them that the place is in, or the code's own. nil where none is meant, or where nobody can tell."
	^ AllocationDomain workingDuring: [ self privateIndexOf: aSymbol in: aCompiledCode before: aPc ]
]

{ #category : #'instance creation' }
SourcePositions class >> ofCharacters: anInteger [
	"For several questions in a row: methods whose sources have at most anInteger characters together are compiled."
	^ self new setCharacters: anInteger
]

{ #category : #private }
SourcePositions class >> privateIndexOf: aSymbol in: aCompiledCode before: aPc [
	| entry mark merged var slot |
	entry := self entryOf: aCompiledCode.
	entry isNil ifTrue: [ ^ nil ].
	mark := self markIn: (entry at: 1) before: aPc.
	mark isNil ifTrue: [ ^ nil ].
	merged := (entry at: 2) select: [ :each | (each at: 3) includesKey: aSymbol ].
	"Who is around begins earlier, so the last of those that the place is in is the innermost."
	merged do: [ :each | ((each at: 1) <= (mark at: 2) and: [ (mark at: 3) <= (each at: 2) ]) ifTrue: [ slot := (each at: 3) at: aSymbol ] ].
	slot isNil ifTrue: [ | inMerged |
		inMerged := (merged collect: [ :each | (each at: 3) at: aSymbol ]) asSet.
		aCompiledCode temps doWithIndex: [ :each :index |
			((each at: 1) == aSymbol and: [ (inMerged includes: index - 1) not ]) ifTrue: [ slot := index - 1 ] ] ].
	^ slot isNil ifTrue: [ nil ] ifFalse: [ slot + 1 ]
]

{ #category : #private }
SourcePositions class >> markIn: aTable before: aPc [
	| var mark |
	aTable do: [ :each | (each at: 1) < aPc ifTrue: [ mark := each ] ].
	^ mark
]

{ #category : #private }
SourcePositions class >> methodOf: aCompiledCode [
	^ (aCompiledCode isKindOf: CompiledBlock) ifTrue: [ aCompiledCode method ] ifFalse: [ aCompiledCode ]
]

{ #category : #private }
SourcePositions class >> entryOf: aCompiledCode [
	^ (self tablesOf: (self methodOf: aCompiledCode)) ifNotNil: [ :tables | tables at: aCompiledCode ifAbsent: [ nil ] ]
]

{ #category : #private }
SourcePositions class >> privateRangeIn: aCompiledCode before: aPc [
	^ self rangeIn: aCompiledCode entry: (self entryOf: aCompiledCode) before: aPc
]

{ #category : #private }
SourcePositions class >> rangeIn: aCompiledCode entry: anEntryOrNil before: aPc [
	^ anEntryOrNil ifNotNil: [ :entry |
		(self markIn: (entry at: 1) before: aPc) ifNotNil: [ :mark |
			self charactersOf: (self methodOf: aCompiledCode) sourceCode from: (mark at: 2) to: (mark at: 3) ] ]
]

{ #category : #private }
SourcePositions class >> tablesOf: aCompiledMethod [
	"For the method and each of its blocks, in an IdentityDictionary, { the places of its instructions in their order, each as
	{ pc. the start and the end of the expression in the source's UTF-8 encoding }. the blocks that are merged into it (PositionedGenerator). its own start
	and end }. nil where the source isn't the code's."
	| source generator model answer |
	source := aCompiledMethod sourceCode.
	(source isNil or: [ aCompiledMethod methodClass isNil ]) ifTrue: [ ^ nil ].
	generator := PositionedGenerator
		context: (ScopeAnalyser for: aCompiledMethod methodClass)
		policy: (ScopeAnalyser temporariesPolicyOf: aCompiledMethod methodClass).
	model := [ self modelOf: aCompiledMethod source: source by: generator ] on: CompileError do: [ :error | error return: nil ].
	model isNil ifTrue: [ ^ nil ].
	(model selector == aCompiledMethod selector and: [ (Recompiler compare: aCompiledMethod with: model) isNil ]) ifFalse: [ ^ nil ].
	answer := IdentityDictionary new.
	answer at: aCompiledMethod put: { generator methodTable. generator mergedInMethod. 0. source utf8Encoded size }.
	self blocksIn: aCompiledMethod models: model do: [ :block :blockModel |
		answer at: block put: {
			generator tableOfBlockAt: blockModel sourceStart.
			generator mergedInBlockAt: blockModel sourceStart.
			blockModel sourceStart.
			blockModel sourceEnd } ].
	^ answer
]

{ #category : #private }
SourcePositions class >> modelOf: aCompiledMethod source: aString by: aGenerator [
	^ aCompiledMethod selector == #DoIt
		ifTrue: [ aGenerator compileDoIt: (Parser parseDoIt: aString) ]
		ifFalse: [ aGenerator compileMethod: (Parser parseMethod: aString) ]
]

{ #category : #private }
SourcePositions class >> blocksIn: aCompiledCode models: aModel do: aBlock [
	"Evaluate aBlock with each block in the code and its model. The literals of the two agree, so they stand at the same places."
	aCompiledCode literals doWithIndex: [ :literal :index |
		(literal isKindOf: CompiledBlock) ifTrue: [
			| model |
			model := aModel literals at: index.
			aBlock value: literal value: model.
			self blocksIn: literal models: model do: aBlock ] ]
]

{ #category : #private }
SourcePositions class >> charactersOf: aString from: start to: end [
	"The Interval of the characters that the bytes from start up to end of aString's UTF-8 encoding are; the offsets are a node's."
	| bytes |
	bytes := aString utf8Encoded.
	bytes size = aString size ifTrue: [ ^ start + 1 to: end ].
	^ (bytes copyFrom: 1 to: start) utf8Decoded size + 1 to: (bytes copyFrom: 1 to: end) utf8Decoded size
]

{ #category : #asking }
SourcePositions class >> lineOf: anInterval in: aString width: anInteger [
	"For people: the line of aString in which the characters of anInterval begin, as { its number. the line without the white space around it. the first and the
	last character of them in it }. What goes on in the next lines is marked up to the end of this one. Of a line longer than anInteger it is so much, with a
	little of what is before the first character."
	^ self lineOf: anInterval in: aString starts: (self lineStartsOf: aString) width: anInteger
]

{ #category : #private }
SourcePositions class >> lineStartsOf: aString [
	"The index of each line's first character."
	| starts lineFeed |
	starts := OrderedCollection with: 1.
	lineFeed := Character value: 10.
	1 to: aString size do: [ :index | (aString at: index) == lineFeed ifTrue: [ starts addLast: index + 1 ] ].
	^ starts
]

{ #category : #private }
SourcePositions class >> lineOf: anInterval in: aString starts: lineStarts width: anInteger [
	| var number var first var last begin |
	number := lineStarts size.
	[ (lineStarts at: number) > anInterval first ] whileTrue: [ number := number - 1 ].
	first := lineStarts at: number.
	last := number = lineStarts size ifTrue: [ aString size ] ifFalse: [ (lineStarts at: number + 1) - 2 ].
	[ first < anInterval first and: [ (aString at: first) isSeparator ] ] whileTrue: [ first := first + 1 ].
	[ last > anInterval first and: [ (aString at: last) isSeparator ] ] whileTrue: [ last := last - 1 ].
	begin := last - first < anInteger ifTrue: [ first ] ifFalse: [ anInterval first - 40 max: first ].
	^ {
		number.
		aString copyFrom: begin to: (last min: begin + anInteger - 1).
		anInterval first - begin + 1.
		((anInterval last min: last) - begin + 1) min: anInteger }
]

{ #category : #initialization }
SourcePositions >> setCharacters: anInteger [
	charactersLeft := anInteger.
	methods := IdentityDictionary new
]

{ #category : #asking }
SourcePositions >> lineOf: aContext width: anInteger ifTooLong: aBlock [
	"The line in which aContext is, live in this process, with its expression in it: see the class side's lineOf:in:width:. nil where nobody can tell, and the
	value of aBlock where its method is longer than what is left of my bound."
	^ AllocationDomain workingDuring: [
		| code |
		code := aContext method.
		(self knownOf: (self class methodOf: code))
			ifNil: [ aBlock value ]
			ifNotNil: [ :known | | entry |
				entry := (known at: 1) ifNotNil: [ :tables | tables at: code ifAbsent: [ nil ] ].
				(self class rangeIn: code entry: entry before: aContext pc) ifNotNil: [ :range |
					self class lineOf: range in: (known at: 2) starts: (known at: 3) width: anInteger ] ] ]
]

{ #category : #private }
SourcePositions >> knownOf: aCompiledMethod [
	"{ its tables, or nil where nobody can tell. its source. where the lines of it begin }, made once. nil where it is longer than what is left of my bound."
	^ methods at: aCompiledMethod ifAbsent: [
		| source |
		source := aCompiledMethod sourceCode ifNil: [ '' ].
		source size > charactersLeft
			ifTrue: [ nil ]
			ifFalse: [
				charactersLeft := charactersLeft - source size.
				methods at: aCompiledMethod put: { self class tablesOf: aCompiledMethod. source. self class lineStartsOf: source } ] ]
]
