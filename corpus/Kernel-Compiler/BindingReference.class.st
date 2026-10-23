"I am a binding reference in a literal frame (ADR-021 B.1, B.2), the mirror of
mt_bytecode::model::Literal::Global and Literal::ClassVariable: a global binding named by its
Symbol (className nil), or a class variable named by the class that declares it and the variable's
name. The compiled code reads and writes the binding through pushGlobal and storeGlobal (a shared
location under ADR-006, never a pushLiteral); the assembly (B.2) resolves me to the image's existing
global_binding object by name — a name bound nowhere is CompilationError: undeclared — so a model
names its bindings and holds none, and crosses a callback boundary as a value (B.5). printOn: prints
the disassembler's forms: Array (global), Point.Registry (class variable)."
Class {
	#name : #BindingReference,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #className, #name ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
BindingReference class >> global: aSymbol [
	"The reference to the global binding aSymbol."
	^ self basicNew setClassName: nil name: aSymbol; complete
]

{ #category : #'instance creation' }
BindingReference class >> classVariable: aSymbol of: aClassName [
	"The reference to the class variable aSymbol declared by the class aClassName."
	^ self basicNew setClassName: aClassName name: aSymbol; complete
]

{ #category : #initialization }
BindingReference >> setClassName: aClassNameOrNil name: aSymbol [
	className := aClassNameOrNil.
	name := aSymbol
]

{ #category : #accessing }
BindingReference >> className [
	"The declaring class of a class variable, nil for a global."
	^ className
]

{ #category : #accessing }
BindingReference >> name [
	^ name
]

{ #category : #testing }
BindingReference >> isGlobal [
	^ className isNil
]

{ #category : #testing }
BindingReference >> isClassVariable [
	^ className notNil
]

{ #category : #printing }
BindingReference >> printOn: aStream [
	className isNil
		ifTrue: [ aStream nextPutAll: name asString; nextPutAll: ' (global)' ]
		ifFalse: [ aStream nextPutAll: className asString; nextPut: $.; nextPutAll: name asString; nextPutAll: ' (class variable)' ]
]
