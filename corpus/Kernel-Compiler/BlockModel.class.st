"I am a compiled block before it is lowered into a CompiledBlock (ADR-021 B.1, B.2), the mirror of
mt_bytecode::model::CompiledBlock, field by field: numArgs (the arguments occupy temporary slots
0..numArgs - 1), numTemps (every slot, arguments included: temps size), maxStack (the operand
stack's deepest point), temps (TempDecls, one per slot, a read-only Array), literals (the literal
frame: values — Integers, Floats, Characters, Strings, Symbols, ByteArrays, true, false, nil,
read-only literal Arrays —, BindingReferences and nested BlockModels, a read-only Array), bytecodes
(a ByteArray of bytecode version 2), manifest (my ManifestModel), hasNonLocalReturn (a ^ occurs
lexically in me or a nested block: contains_lexical_nlr, §6.9.6), homeDepth (1 for a block written
directly in the method) and sourceStart/sourceEnd (my byte range in the method's source, a Rust
Span: the SOURCE slot's pair). The assembly lowers me into the block's eleven header slots and its
literal frame (mt_bytecode::layout::block) and my manifest into a CaptureManifest. A value, so that
a MethodModel holding me crosses a callback boundary (B.5); the printer prints me as the
disassembler prints a block section."
Class {
	#name : #BlockModel,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #numArgs, #numTemps, #maxStack, #temps, #literals, #bytecodes, #manifest, #hasNonLocalReturn, #homeDepth, #sourceStart, #sourceEnd ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
BlockModel class >> numArgs: anArgCount numTemps: aTempCount maxStack: aDepth temps: tempDecls literals: literalValues bytecodes: aByteArray manifest: aManifestModel hasNonLocalReturn: aBoolean homeDepth: aLevel sourceStart: aStart sourceEnd: anEnd [
	"The block with every field given; temps and literals are copied read-only."
	^ self basicNew
		setNumArgs: anArgCount
			numTemps: aTempCount
			maxStack: aDepth
			temps: tempDecls asArray asReadOnlyCopy
			literals: literalValues asArray asReadOnlyCopy
			bytecodes: aByteArray
			manifest: aManifestModel
			hasNonLocalReturn: aBoolean
			homeDepth: aLevel
			sourceStart: aStart
			sourceEnd: anEnd;
		complete
]

{ #category : #initialization }
BlockModel >> setNumArgs: anArgCount numTemps: aTempCount maxStack: aDepth temps: tempDecls literals: literalValues bytecodes: aByteArray manifest: aManifestModel hasNonLocalReturn: aBoolean homeDepth: aLevel sourceStart: aStart sourceEnd: anEnd [
	numArgs := anArgCount.
	numTemps := aTempCount.
	maxStack := aDepth.
	temps := tempDecls.
	literals := literalValues.
	bytecodes := aByteArray.
	manifest := aManifestModel.
	hasNonLocalReturn := aBoolean.
	homeDepth := aLevel.
	sourceStart := aStart.
	sourceEnd := anEnd
]

{ #category : #accessing }
BlockModel >> numArgs [
	^ numArgs
]

{ #category : #accessing }
BlockModel >> numTemps [
	^ numTemps
]

{ #category : #accessing }
BlockModel >> maxStack [
	^ maxStack
]

{ #category : #accessing }
BlockModel >> temps [
	"The slot declarations, a read-only Array of TempDecls."
	^ temps
]

{ #category : #accessing }
BlockModel >> literals [
	"The literal frame, a read-only Array."
	^ literals
]

{ #category : #accessing }
BlockModel >> bytecodes [
	^ bytecodes
]

{ #category : #accessing }
BlockModel >> manifest [
	^ manifest
]

{ #category : #accessing }
BlockModel >> hasNonLocalReturn [
	^ hasNonLocalReturn
]

{ #category : #accessing }
BlockModel >> homeDepth [
	^ homeDepth
]

{ #category : #accessing }
BlockModel >> sourceStart [
	^ sourceStart
]

{ #category : #accessing }
BlockModel >> sourceEnd [
	^ sourceEnd
]

{ #category : #accessing }
BlockModel >> blocks [
	"The nested blocks, depth first in literal order (CompiledBlock literals)."
	^ MethodModel blocksIn: literals
]

{ #category : #printing }
BlockModel >> printOn: aStream [
	"The block as the disassembler prints a top-level block section, without a method around it."
	MethodModel printBlock: self index: 0 chain: (Array with: #()) indent: '' on: aStream
]
