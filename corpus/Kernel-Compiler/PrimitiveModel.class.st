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
