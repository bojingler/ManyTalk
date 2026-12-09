"I am the executable form of a method: bytecode, literals, the selector and the class I was
installed in, plus my pragmas (spec §28.3: methods are validated resources; installing or
removing me is a code-modification boundary), my protocol (category, the Tonel method category
browsers group selectors by) and, in an image built with sources, my source text (sourceCode).
I am runtime-protected; the accessors are primitives and every one of them is an immutable read
(§28.1 logical reflection). pragmas answers an Array of Associations from pragma selector to
argument Array, for instance #conforms: -> #('F-34.3-047'), which is how the conformance runner
finds its rows; the primitive: declaration is not among them and is answered by primitiveName.

The reflection of ADR-021 B.2 (slice WS-B6.2) reads my compiled form for the bootstrap
fixpoint's comparison (Recompiler, B.4) and the compiler's tests: bytecodes (a ByteArray copy),
literals (an Array copy of the literal frame — immediates, values, the image's binding objects,
my CompiledBlocks, read-only literal Arrays), header ({ numArgs. numTemps. maxStack.
primitiveName. category }), temps (one { name. kind } per temporary slot, the kind #argument,
#temporary or #binding) and disassembly (the Rust disassembler's text, with every block). Every
one is a fresh copy; none exposes an address (§31).

My blocks (branch TESSERA, ADR-T01 F row H10; decision T18) are the CompiledBlocks of my literal
frame and of theirs, counted from 1 depth first in literal order, a block before the blocks
nested in it — the order disassembly lists them; a literal block of an inlined form (ifTrue:, a
binding block, a loop body) compiled to control flow and is none. blocks answers them, blockCount
counts them, isCleanBlockAt: tells the clean ones, and cleanBlockAt:copying: makes a closure of a
clean one over the captured values BlockClosure >> cleanParts answered, so that a TESSERA home can
register every clean block of its classes' methods by class, side, selector and index and run a
block request with the captured values it carries."
Class {
	#name : #CompiledMethod,
	#superclass : #IdentityObject,
	#category : 'Kernel-Closures'
}

{ #category : #'instance creation' }
CompiledMethod class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
CompiledMethod >> selector [
	<primitive: #methodSelector>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> methodClass [
	"The class (or metaclass) the method was compiled for."
	<primitive: #methodClass>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> numArgs [
	<primitive: #methodNumArgs>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> pragmas [
	"An Array of Associations, pragma selector -> Array of literal arguments, in source order."
	<primitive: #methodPragmas>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> pragmaAt: aSymbol [
	"The argument Array of the first pragma with selector aSymbol, or nil."
	self pragmas do: [ :each | each key == aSymbol ifTrue: [ ^ each value ] ].
	^ nil
]

{ #category : #accessing }
CompiledMethod >> primitiveName [
	"The symbolic name from the primitive: declaration of the method, or nil when it has none
	(the declaration is not among pragmas)."
	<primitive: #methodPrimitiveName>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> category [
	"The protocol the method was filed under in its source ({ #category : #accessing }), as a
	Symbol, or nil for a method compiled without one (a doit)."
	<primitive: #methodCategory>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> sourceCode [
	"The source text of the method (pattern and body) as a String, or nil in an image built
	without sources (manytalk build --no-sources)."
	<primitive: #methodSource>
	self primitiveFailed
]

{ #category : #testing }
CompiledMethod >> hasPragma: aSymbol [
	^ (self pragmaAt: aSymbol) notNil
]

{ #category : #'accessing compiled form' }
CompiledMethod >> bytecodes [
	"A fresh ByteArray copy of my bytecodes (ADR-021 B.2)."
	<primitive: #methodBytecodes>
	self primitiveFailed
]

{ #category : #'accessing compiled form' }
CompiledMethod >> literals [
	"A fresh Array copy of my literal frame in literal order: immediates, values, the image's
	binding objects (compare them by identity), my CompiledBlocks and read-only literal Arrays
	(ADR-021 B.2)."
	<primitive: #methodLiterals>
	self primitiveFailed
]

{ #category : #'accessing compiled form' }
CompiledMethod >> header [
	"{ numArgs. numTemps. maxStack. primitiveName. category }: the arity, the number of
	temporary slots (arguments included), the operand stack's deepest point, the primitive
	declaration's name Symbol or nil, and the category Symbol or nil (ADR-021 B.2)."
	<primitive: #methodHeader>
	self primitiveFailed
]

{ #category : #'accessing compiled form' }
CompiledMethod >> numTemps [
	"The number of temporary slots, arguments included."
	^ self header at: 2
]

{ #category : #'accessing compiled form' }
CompiledMethod >> maxStack [
	"The operand stack's deepest point."
	^ self header at: 3
]

{ #category : #'accessing compiled form' }
CompiledMethod >> temps [
	"One fresh { name. kind } Array per temporary slot, in slot order: the name a Symbol
	(a compiler-generated slot is #'limit#1'), the kind #argument, #temporary or #binding as the
	TEMPS slot holds it (ADR-005, ADR-012 §5; ADR-021 B.2)."
	<primitive: #methodTemps>
	self primitiveFailed
]

{ #category : #'accessing compiled form' }
CompiledMethod >> disassembly [
	"The Rust disassembler's text of my compiled form with every block (mt_bytecode::disassemble_method),
	for the fixpoint's report (ADR-021 B.4); a numeric literal prints its value."
	<primitive: #methodDisassemble>
	self primitiveFailed
]

{ #category : #'clean blocks' }
CompiledMethod >> blocks [
	"A fresh Array of my CompiledBlocks in the order of their indices: depth first over my literal
	frame in literal order, each block followed by the blocks nested in it (the order disassembly
	lists them; ADR-T01 F row H10)."
	| blocks |
	blocks := OrderedCollection new.
	self addBlocksOf: self to: blocks.
	^ blocks asArray
]

{ #category : #'clean blocks' }
CompiledMethod >> blockCount [
	"How many blocks I have (blocks size; ADR-T01 F row H10)."
	^ self blocks size
]

{ #category : #'clean blocks' }
CompiledMethod >> isCleanBlockAt: anInteger [
	"Whether anInteger names one of my blocks and that block is clean, so that
	cleanBlockAt:copying: rebuilds it (ADR-T01 F row H10)."
	| blocks |
	blocks := self blocks.
	^ (anInteger isInteger and: [ anInteger >= 1 and: [ anInteger <= blocks size ] ])
		and: [ (blocks at: anInteger) isClean ]
]

{ #category : #'clean blocks' }
CompiledMethod >> cleanBlockAt: anInteger copying: anArray [
	"A new closure of my clean block at anInteger (blocks) whose captured values are anArray's
	elements, in the order of the block's manifest's immutable bindings — the copiedValues
	BlockClosure >> cleanParts answers —, made in the calling process. It has no home activation
	to return to and never reads self, being clean. CleanBlockError naming why for an index that
	names no clean block, anArray not an Array or not of the block's count of values; reading
	anArray's elements is the caller's (OwnershipError). ADR-T01 F row H10."
	<primitive: #methodCleanBlockAtCopying>
	^ self refuseCleanBlockAt: anInteger copying: anArray
]

{ #category : #private }
CompiledMethod >> refuseCleanBlockAt: anInteger copying: anArray [
	"The body of cleanBlockAt:copying:, whose primitive failed: signal CleanBlockError naming the
	first reason."
	| blocks block count |
	blocks := self blocks.
	(anInteger isInteger and: [ anInteger >= 1 and: [ anInteger <= blocks size ] ])
		ifFalse: [
			^ CleanBlockError
				signalReason: #noSuchBlock
				text: self printString , ' has no block ' , anInteger printString ].
	block := blocks at: anInteger.
	block cleanRefusal ifNotNil: [ :reason | ^ CleanBlockError signalReason: reason ].
	anArray class == Array
		ifFalse: [
			^ CleanBlockError
				signalReason: #notAnArray
				text: 'the captured values of a clean block are an Array, not ' , anArray printString ].
	count := block captureManifest immutableBindings size.
	^ CleanBlockError
		signalReason: #valueCount
		text: 'block ' , anInteger printString , ' of ' , self printString , ' captures '
			, count printString , ' values, not ' , anArray size printString
]

{ #category : #private }
CompiledMethod >> addBlocksOf: aCompiledCode to: anOrderedCollection [
	aCompiledCode literals do: [ :each |
		(each isKindOf: CompiledBlock) ifTrue: [
			anOrderedCollection add: each.
			self addBlocksOf: each to: anOrderedCollection ] ]
]

{ #category : #printing }
CompiledMethod >> printOn: aStream [
	aStream print: self methodClass; nextPutAll: '>>'; nextPutAll: self selector
]

{ #category : #copying }
CompiledMethod >> deepCopyInto: copies [
	"A method is runtime metadata: its own deep copy (D174 (3))."
	^ self
]

{ #category : #copying }
CompiledMethod >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
