"I am the executable form of a block literal: bytecode and literals, my arity, and the
compiler-established capture manifest (spec §6.8.3) that boundary invocation and safe-callable
construction validate against. I am a literal of my enclosing CompiledMethod and
runtime-protected; the accessors are primitives. The reflection of ADR-021 B.2 (slice WS-B6.2)
reads my compiled form for the bootstrap fixpoint (Recompiler, B.4): bytecodes, literals, header
({ numArgs. numTemps. maxStack. homeDepth. hasNonLocalReturn }, from which homeDepth reads),
temps and disassembly (my instructions alone, mt_bytecode::disassemble_code), each a fresh copy.
cleanRefusal and isClean say whether a closure of mine can be taken apart into its captured values
and rebuilt from them (BlockClosure >> cleanParts, CompiledMethod >> cleanBlockAt:copying:;
branch TESSERA, ADR-T01 F row H10)."
Class {
	#name : #CompiledBlock,
	#superclass : #IdentityObject,
	#category : 'Kernel-Closures'
}

{ #category : #'instance creation' }
CompiledBlock class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
CompiledBlock >> numArgs [
	<primitive: #compiledBlockNumArgs>
	self primitiveFailed
]

{ #category : #accessing }
CompiledBlock >> method [
	"The CompiledMethod the block literal belongs to."
	<primitive: #compiledBlockMethod>
	self primitiveFailed
]

{ #category : #accessing }
CompiledBlock >> captureManifest [
	"The protected CaptureManifest (§6.8.3), as a read-only description."
	<primitive: #compiledBlockManifest>
	self primitiveFailed
]

{ #category : #'clean blocks' }
CompiledBlock >> cleanRefusal [
	"nil when I am clean, otherwise the Symbol of the first reason I am not: #receiver,
	#classVariable, #thisContext, #mutableCell or #nonLocalReturn, as BlockClosure >>
	cleanRefusal answers it for a closure of mine (ADR-T01 F row H10)."
	<primitive: #blockCleanRefusal>
	self primitiveFailed
]

{ #category : #'clean blocks' }
CompiledBlock >> isClean [
	"Whether a closure of mine can be taken apart and rebuilt (ADR-T01 F row H10)."
	^ self cleanRefusal isNil
]

{ #category : #testing }
CompiledBlock >> hasNonLocalReturn [
	"Whether a ^ occurs lexically in the block body or a nested block (§6.9.6)."
	^ self captureManifest hasNonLocalReturn
]

{ #category : #'accessing compiled form' }
CompiledBlock >> bytecodes [
	"A fresh ByteArray copy of my bytecodes (ADR-021 B.2)."
	<primitive: #methodBytecodes>
	self primitiveFailed
]

{ #category : #'accessing compiled form' }
CompiledBlock >> literals [
	"A fresh Array copy of my literal frame in literal order (ADR-021 B.2)."
	<primitive: #methodLiterals>
	self primitiveFailed
]

{ #category : #'accessing compiled form' }
CompiledBlock >> header [
	"{ numArgs. numTemps. maxStack. homeDepth. hasNonLocalReturn } (ADR-021 B.2)."
	<primitive: #methodHeader>
	self primitiveFailed
]

{ #category : #'accessing compiled form' }
CompiledBlock >> numTemps [
	^ self header at: 2
]

{ #category : #'accessing compiled form' }
CompiledBlock >> maxStack [
	^ self header at: 3
]

{ #category : #'accessing compiled form' }
CompiledBlock >> homeDepth [
	"My lexical depth: 1 for a block written directly in the method (§6.8.8)."
	^ self header at: 4
]

{ #category : #'accessing compiled form' }
CompiledBlock >> temps [
	"One fresh { name. kind } Array per temporary slot, in slot order (ADR-021 B.2)."
	<primitive: #methodTemps>
	self primitiveFailed
]

{ #category : #'accessing compiled form' }
CompiledBlock >> disassembly [
	"The Rust disassembler's text of my instructions (mt_bytecode::disassemble_code)."
	<primitive: #methodDisassemble>
	self primitiveFailed
]

{ #category : #printing }
CompiledBlock >> printOn: aStream [
	aStream nextPutAll: 'a CompiledBlock in '; print: self method
]

{ #category : #copying }
CompiledBlock >> deepCopyInto: copies [
	"A compiled block is runtime metadata: its own deep copy (D174 (3))."
	^ self
]

{ #category : #copying }
CompiledBlock >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
