"I am one temporary slot of a method or block frame (ADR-021 B.1), the mirror of
mt_bytecode::model::TempDecl: the slot's source name (a Symbol; a compiler-generated slot has a name
that is not an identifier, such as #'each#1') and its kind — #argument (a method or block argument,
bound by the send, never stored, ADR-004), #temporary (a mutable cell: a | var x | temporary, or
every plain temporary under the #classic package policy) or #binding (an assign-once or initialised
temporary, an inlined binding-block parameter or an inlined loop variable: initialised once per
evaluation by popBindTemporary, never stored; ADR-012 §5). These are the kind Symbols of the
compiled method's TEMPS slot (ADR-005; mt_bytecode::layout::method::TEMPS), which the assembly
(B.2) writes as they are and methodTemps answers; the capture kind of a slot a block reads follows
from the kind (captureKind: #mutableCell for a cell, #immutableBinding otherwise, §6.8.3)."
Class {
	#name : #TempDecl,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #name, #kind ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
TempDecl class >> name: aSymbol kind: aKind [
	"The declaration of the slot aSymbol with the kind #argument, #temporary or #binding."
	^ self basicNew setName: aSymbol kind: aKind; complete
]

{ #category : #constants }
TempDecl class >> kinds [
	^ #(#argument #temporary #binding)
]

{ #category : #initialization }
TempDecl >> setName: aSymbol kind: aKind [
	name := aSymbol.
	kind := aKind
]

{ #category : #accessing }
TempDecl >> name [
	^ name
]

{ #category : #accessing }
TempDecl >> kind [
	"#argument, #temporary or #binding."
	^ kind
]

{ #category : #accessing }
TempDecl >> label [
	"The word the disassembler prints: argument, temporary or binding."
	^ kind asString
]

{ #category : #testing }
TempDecl >> isMutable [
	"Whether code may store into the slot (TempKind::is_mutable)."
	^ kind == #temporary
]

{ #category : #accessing }
TempDecl >> captureKind [
	"How a block that reads the slot from an inner scope classifies it: #mutableCell or
	#immutableBinding (TempKind::capture_kind)."
	^ self isMutable ifTrue: [ #mutableCell ] ifFalse: [ #immutableBinding ]
]

{ #category : #printing }
TempDecl >> printOn: aStream [
	aStream nextPutAll: name asString; nextPut: $(; nextPutAll: self label; nextPut: $)
]
