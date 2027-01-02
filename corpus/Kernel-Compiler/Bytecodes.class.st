"I am the opcode table of bytecode version 2 (ADR-005; mt_bytecode::opcode), the vocabulary the
models' printer decodes with (MethodModel printOn:) and the one slice WS-B6.2's CodeGenerator
encodes and BytecodeVerifier checks against. Every instruction is one opcode byte followed by its
operand bytes: no operand (pushSelf, pushNil, pushTrue, pushFalse, pushThisContext, returnMethod,
returnBlock, returnNonLocal, pop, dup), one byte (pushReceiverVariable, pushTemporary, pushLiteral,
pushGlobal, their store and popStore forms, popBindTemporary, sendSpecial), two bytes
(pushOuterTemporary level index and its store forms, send selector arity, superSend, createBlock
block copied) or a little-endian 16-bit jump distance from the end of the instruction (jump,
jumpIfTrue, jumpIfFalse, jumpBackward). The prefix ext hi1 hi2 extends the byte operands of the
instruction that follows (hi1 * 256 + lo, hi2 * 256 + lo) and forms one instruction with it; before
an instruction without byte operands, or with a non-zero hi2 before a single-operand instruction, it
is a decoding error. sendSpecial n names one of the fourteen special selectors (+ - * / // \\ < > <=
>= = ~= == ~~), every one binary.

decode:at: answers one decoded instruction as a read-only Array { mnemonic. a. b. next } — the
mnemonic the disassembler prints, the operands widened (0 when absent) and the offset of the next
instruction — or { #error. message. nil. nil } with the Rust decoder's message (unknown opcode 0x77,
instruction runs past the end of the code, invalid ext prefix, unknown special selector 20). I am a
class-side vocabulary over literal tables, pure (ADR-009 P8)."
Class {
	#name : #Bytecodes,
	#superclass : #ValueObject,
	#kind : #abstract,
	#classVars : [ 'Rows' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'class initialization' }
Bytecodes class >> initialize [
	Rows := self makeRows
]

{ #category : #private }
Bytecodes class >> makeRows [
	"Each opcode's row, under its byte and under its mnemonic: that of opcodes, and behind it the stack effect, or nil where that depends on an operand."
	| rows |
	rows := IdentityDictionary new.
	self opcodes do: [ :each | | row |
		row := { each at: 1. each at: 2. each at: 3. self fixedEffectOf: (each at: 2) }.
		rows at: (each at: 1) put: row; at: (each at: 2) put: row ].
	^ rows
]

{ #category : #private }
Bytecodes class >> rowOf: aByteOrMnemonic [
	"Its row, or nil. A compilation asks for it with every instruction, so the rows are kept; an image whose classes are not initialised yet has none."
	^ (Rows ifNil: [ self makeRows ]) at: aByteOrMnemonic ifAbsent: [ nil ]
]

{ #category : #constants }
Bytecodes class >> version [
	"The bytecode version the table describes (mt_bytecode::BYTECODE_VERSION)."
	^ 2
]

{ #category : #constants }
Bytecodes class >> opcodes [
	"Every opcode as { byte. mnemonic. operand layout }, in numeric order; the layouts are #none,
	#byte, #twoBytes and #jump."
	^ #(
		#(0 pushReceiverVariable byte)
		#(1 pushTemporary byte)
		#(2 pushOuterTemporary twoBytes)
		#(3 pushLiteral byte)
		#(4 pushGlobal byte)
		#(5 pushSelf none)
		#(6 pushNil none)
		#(7 pushTrue none)
		#(8 pushFalse none)
		#(9 pushThisContext none)
		#(16 storeReceiverVariable byte)
		#(17 storeTemporary byte)
		#(18 storeOuterTemporary twoBytes)
		#(19 storeGlobal byte)
		#(24 popStoreReceiverVariable byte)
		#(25 popStoreTemporary byte)
		#(26 popStoreOuterTemporary twoBytes)
		#(27 popStoreGlobal byte)
		#(28 popBindTemporary byte)
		#(32 send twoBytes)
		#(33 superSend twoBytes)
		#(34 sendSpecial byte)
		#(48 jump jump)
		#(49 jumpIfTrue jump)
		#(50 jumpIfFalse jump)
		#(51 jumpBackward jump)
		#(64 returnMethod none)
		#(65 returnBlock none)
		#(66 returnNonLocal none)
		#(80 createBlock twoBytes)
		#(96 pop none)
		#(97 dup none)
		#(240 ext twoBytes) )
]

{ #category : #constants }
Bytecodes class >> specialSelectors [
	"The fourteen special selectors in index order (mt_bytecode::SpecialSelector)."
	^ #(#+ #- #* #/ #// #\\ #< #> #<= #>= #= #~= #== #~~)
]

{ #category : #constants }
Bytecodes class >> extPrefix [
	"The byte of the ext prefix."
	^ 240
]

{ #category : #accessing }
Bytecodes class >> entryOf: aByte [
	"The table row of an opcode byte, or nil."
	^ self rowOf: aByte
]

{ #category : #accessing }
Bytecodes class >> mnemonicOf: aByte [
	"The mnemonic Symbol of an opcode byte, or nil for a byte that is no opcode."
	| entry |
	entry := self entryOf: aByte.
	^ entry isNil ifTrue: [ nil ] ifFalse: [ entry at: 2 ]
]

{ #category : #accessing }
Bytecodes class >> layoutOf: aByte [
	"The operand layout of an opcode byte: #none, #byte, #twoBytes or #jump; nil for no opcode."
	| entry |
	entry := self entryOf: aByte.
	^ entry isNil ifTrue: [ nil ] ifFalse: [ entry at: 3 ]
]

{ #category : #accessing }
Bytecodes class >> opcodeOf: aMnemonic [
	"The opcode byte of a mnemonic Symbol, or nil."
	^ (self rowOf: aMnemonic) ifNotNil: [ :row | row at: 1 ]
]

{ #category : #accessing }
Bytecodes class >> specialSelectorIndexOf: aSymbol [
	"The sendSpecial operand of a special selector, or nil for an ordinary selector."
	| index |
	index := self specialSelectors indexOf: aSymbol.
	^ index = 0 ifTrue: [ nil ] ifFalse: [ index - 1 ]
]

{ #category : #accessing }
Bytecodes class >> isSafepoint: aMnemonic [
	"Every send and the backward jump (ADR-006 hook 3)."
	^ aMnemonic == #send or: [ aMnemonic == #superSend or: [ aMnemonic == #sendSpecial or: [ aMnemonic == #jumpBackward ] ] ]
]

{ #category : #decoding }
Bytecodes class >> decode: aByteArray at: pc [
	"The instruction at the 0-based offset pc of the bytecodes, as { mnemonic. a. b. next }, or
	{ #error. message. nil. nil } (Instruction::decode)."
	| size var opcode var position var hiA var hiB mnemonic layout var a var b |
	size := aByteArray size.
	pc >= size ifTrue: [ ^ self decodingError: 'instruction runs past the end of the code' ].
	opcode := aByteArray at: pc + 1.
	position := pc + 1.
	hiA := 0.
	hiB := 0.
	opcode = self extPrefix ifTrue: [
		| extendedLayout |
		position + 2 >= size ifTrue: [ ^ self decodingError: 'instruction runs past the end of the code' ].
		hiA := aByteArray at: position + 1.
		hiB := aByteArray at: position + 2.
		opcode := aByteArray at: position + 3.
		position := position + 3.
		extendedLayout := self layoutOf: opcode.
		extendedLayout isNil ifTrue: [ ^ self decodingError: 'unknown opcode ' , (self hexOf: opcode) ].
		((extendedLayout == #byte and: [ hiB = 0 ]) or: [ extendedLayout == #twoBytes and: [ opcode ~= self extPrefix ] ])
			ifFalse: [ ^ self decodingError: 'invalid ext prefix' ] ].
	mnemonic := self mnemonicOf: opcode.
	mnemonic isNil ifTrue: [ ^ self decodingError: 'unknown opcode ' , (self hexOf: opcode) ].
	layout := self layoutOf: opcode.
	a := 0.
	b := 0.
	layout == #byte ifTrue: [
		position >= size ifTrue: [ ^ self decodingError: 'instruction runs past the end of the code' ].
		a := (hiA bitShift: 8) bitOr: (aByteArray at: position + 1).
		position := position + 1 ].
	layout == #twoBytes ifTrue: [
		position + 1 >= size ifTrue: [ ^ self decodingError: 'instruction runs past the end of the code' ].
		a := (hiA bitShift: 8) bitOr: (aByteArray at: position + 1).
		b := (hiB bitShift: 8) bitOr: (aByteArray at: position + 2).
		position := position + 2 ].
	layout == #jump ifTrue: [
		position + 1 >= size ifTrue: [ ^ self decodingError: 'instruction runs past the end of the code' ].
		a := (aByteArray at: position + 1) bitOr: ((aByteArray at: position + 2) bitShift: 8).
		position := position + 2 ].
	(mnemonic == #sendSpecial and: [ a >= self specialSelectors size ]) ifTrue: [
		^ self decodingError: 'unknown special selector ' , a printString ].
	^ (Array with: mnemonic with: a with: b with: position) asReadOnlyCopy
]

{ #category : #decoding }
Bytecodes class >> decodingError: aString [
	^ (Array with: #error with: aString with: nil with: nil) asReadOnlyCopy
]

{ #category : #decoding }
Bytecodes class >> hexOf: aByte [
	"0x77: two lowercase hex digits with the 0x prefix, as Rust's {byte:#04x} prints a byte."
	| digits |
	digits := (aByte printStringBase: 16) asLowercase.
	^ '0x' , (digits size < 2 ifTrue: [ '0' , digits ] ifFalse: [ digits ])
]

{ #category : #decoding }
Bytecodes class >> operandCountOf: aMnemonic [
	"How many operands the disassembler prints after the mnemonic: 0, 1 or 2."
	| layout |
	layout := self layoutOf: (self opcodeOf: aMnemonic).
	layout == #none ifTrue: [ ^ 0 ].
	layout == #twoBytes ifTrue: [ ^ 2 ].
	^ 1
]

{ #category : #decoding }
Bytecodes class >> jumpTargetOf: aMnemonic distance: anInteger next: nextPc [
	"The target of a jump instruction whose next instruction starts at nextPc, or nil for a
	backward jump before the code (Instruction::jump_target); nil for any other instruction."
	(aMnemonic == #jump or: [ aMnemonic == #jumpIfTrue or: [ aMnemonic == #jumpIfFalse ] ]) ifTrue: [ ^ nextPc + anInteger ].
	aMnemonic == #jumpBackward ifTrue: [ ^ nextPc >= anInteger ifTrue: [ nextPc - anInteger ] ifFalse: [ nil ] ].
	^ nil
]

{ #category : #encoding }
Bytecodes class >> encode: aMnemonic a: anA b: aB into: anOrderedCollection [
	"Append the encoding of the instruction to a collection of bytes (Instruction::encode): the
	opcode alone, a little-endian 16-bit jump distance, or the byte operands behind an ext prefix
	when one of them exceeds 255 (slice WS-B6.2, the CodeGenerator's encoder)."
	| row opcode layout |
	row := self rowOf: aMnemonic.
	row isNil ifTrue: [ ^ self error: 'unknown mnemonic ' , aMnemonic printString ].
	opcode := row at: 1.
	layout := row at: 3.
	layout == #none ifTrue: [ anOrderedCollection add: opcode. ^ anOrderedCollection ].
	layout == #jump ifTrue: [
		anOrderedCollection add: opcode; add: (anA bitAnd: 255); add: ((anA bitShift: -8) bitAnd: 255).
		^ anOrderedCollection ].
	(anA > 255 or: [ aB > 255 ]) ifTrue: [
		anOrderedCollection add: self extPrefix; add: ((anA bitShift: -8) bitAnd: 255); add: ((aB bitShift: -8) bitAnd: 255) ].
	anOrderedCollection add: opcode; add: (anA bitAnd: 255).
	layout == #twoBytes ifTrue: [ anOrderedCollection add: (aB bitAnd: 255) ].
	^ anOrderedCollection
]

{ #category : #encoding }
Bytecodes class >> encode: aMnemonic a: anA b: aB [
	"The encoding of one instruction as a ByteArray."
	^ ByteArray withAll: (self encode: aMnemonic a: anA b: aB into: OrderedCollection new)
]

{ #category : #encoding }
Bytecodes class >> stackEffectOf: aMnemonic a: anA b: aB [
	"{ pops. pushes } of the instruction with the operands (Instruction::stack_effect): a send
	pops its receiver and arguments, createBlock its copied values, dup is { 1. 2 }, a store
	{ 1. 1 }."
	(aMnemonic == #send or: [ aMnemonic == #superSend ]) ifTrue: [ ^ Array with: aB + 1 with: 1 ].
	aMnemonic == #createBlock ifTrue: [ ^ Array with: aB with: 1 ].
	^ ((self rowOf: aMnemonic) ifNotNil: [ :row | row at: 4 ]) ifNil: [ self error: 'unknown mnemonic ' , aMnemonic printString ]
]

{ #category : #private }
Bytecodes class >> fixedEffectOf: aMnemonic [
	"{ pops. pushes } of an instruction whose stack effect doesn't depend on an operand, or nil."
	(#(#pushReceiverVariable #pushTemporary #pushOuterTemporary #pushLiteral #pushGlobal #pushSelf #pushNil #pushTrue #pushFalse #pushThisContext) includes: aMnemonic)
		ifTrue: [ ^ #(0 1) ].
	(#(#storeReceiverVariable #storeTemporary #storeOuterTemporary #storeGlobal) includes: aMnemonic)
		ifTrue: [ ^ #(1 1) ].
	(#(#popStoreReceiverVariable #popStoreTemporary #popStoreOuterTemporary #popStoreGlobal #popBindTemporary #pop #jumpIfTrue #jumpIfFalse #returnMethod #returnBlock #returnNonLocal) includes: aMnemonic)
		ifTrue: [ ^ #(1 0) ].
	aMnemonic == #sendSpecial ifTrue: [ ^ #(2 1) ].
	(aMnemonic == #jump or: [ aMnemonic == #jumpBackward ]) ifTrue: [ ^ #(0 0) ].
	aMnemonic == #dup ifTrue: [ ^ #(1 2) ].
	^ nil
]

{ #category : #accessing }
Bytecodes class >> isJump: aMnemonic [
	"Whether the instruction is a jump of any kind (Instruction::is_jump)."
	^ aMnemonic == #jump or: [ aMnemonic == #jumpIfTrue or: [ aMnemonic == #jumpIfFalse or: [ aMnemonic == #jumpBackward ] ] ]
]

{ #category : #accessing }
Bytecodes class >> isTerminal: aMnemonic [
	"Whether control never falls through to the next instruction (Instruction::is_terminal)."
	^ aMnemonic == #jump or: [ aMnemonic == #jumpBackward or: [ aMnemonic == #returnMethod or: [ aMnemonic == #returnBlock or: [ aMnemonic == #returnNonLocal ] ] ] ]
]

{ #category : #decoding }
Bytecodes class >> instructionsOf: aByteArray do: aBlock [
	"Evaluate aBlock with the offset and the decoded Array of every instruction in order; a
	decoding error ends the walk after aBlock saw its { #error. message. nil. nil }."
	| var pc |
	pc := 0.
	[ pc < aByteArray size ] whileTrue: [
		| decoded |
		decoded := self decode: aByteArray at: pc.
		aBlock value: pc value: decoded.
		(decoded at: 1) == #error ifTrue: [ ^ self ].
		pc := decoded at: 4 ]
]
