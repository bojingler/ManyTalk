"I am the primitive declaration of a method (ADR-021 B.1, B.2), the mirror of
mt_bytecode::model::PrimitiveDecl: the primitive name (a Symbol, <primitive: #integerArithmetic>),
the module when given (module:), the effect category of §30.1 (effect:, a Symbol of the vocabulary
pure immutableRead managedReadWrite processState authority suspension independentCreation external
reflectiveModification diagnostics unclassified; ADR-006 hook 9: every primitive is declared with its
category, and the back end takes the registry's category over the pragma's) and the name of the
temporary that receives the failure code (error: ec), or nil. The assembly (B.2) lowers me into the
method's PRIMITIVE slot, where the error variable becomes its slot index; CompiledMethod >>
primitiveName answers the name back. A numbered primitive never reaches me: PolicyRules refuses it
(ADR-004). printOn: prints the disassembler's line: primitive #name module #Mod effect pure error ec."
Class {
	#name : #PrimitiveModel,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #name, #module, #effect, #errorVariable ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
PrimitiveModel class >> name: aSymbol module: aModuleOrNil effect: anEffect errorVariable: aVariableOrNil [
	^ self basicNew setName: aSymbol module: aModuleOrNil effect: anEffect errorVariable: aVariableOrNil; complete
]

{ #category : #'primitive table' }
PrimitiveModel class >> registeredEffectOf: aSymbol [
	"The effect category this image's runtime registers for the primitive aSymbol, as its Symbol,
	or nil for a name no primitive table registers (ADR-006 hook 9; ADR-021 B.2): what the Rust
	compiler reads from GlobalScope::primitive_effect, so that the back end records the registry's
	category over the pragma's and refuses a declaration that contradicts it."
	<primitive: #primitiveEffect>
	^ nil
]

{ #category : #constants }
PrimitiveModel class >> effectCategories [
	"The effect categories of §30.1 in declaration order, with #unclassified for a declaration
	that names none (EffectCategory::ALL)."
	^ #(#pure #immutableRead #managedReadWrite #processState #authority #suspension #independentCreation #external #reflectiveModification #diagnostics #unclassified)
]

{ #category : #initialization }
PrimitiveModel >> setName: aSymbol module: aModuleOrNil effect: anEffect errorVariable: aVariableOrNil [
	name := aSymbol.
	module := aModuleOrNil.
	effect := anEffect.
	errorVariable := aVariableOrNil
]

{ #category : #accessing }
PrimitiveModel >> name [
	^ name
]

{ #category : #accessing }
PrimitiveModel >> module [
	"The module Symbol, or nil."
	^ module
]

{ #category : #accessing }
PrimitiveModel >> effect [
	"The effect category Symbol."
	^ effect
]

{ #category : #accessing }
PrimitiveModel >> errorVariable [
	"The name of the error-code temporary, or nil."
	^ errorVariable
]

{ #category : #printing }
PrimitiveModel >> printOn: aStream [
	aStream nextPutAll: 'primitive #'; nextPutAll: name asString.
	module isNil ifFalse: [ aStream nextPutAll: ' module #'; nextPutAll: module asString ].
	aStream nextPutAll: ' effect '; nextPutAll: effect asString.
	errorVariable isNil ifFalse: [ aStream nextPutAll: ' error '; nextPutAll: errorVariable asString ]
]
