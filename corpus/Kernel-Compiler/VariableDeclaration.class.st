"I am one class-side declaration of a Tonel class header (ADR-014 §2, ADR-021 F.1; the mirror of
mt_syntax::tonel::ClassSideDeclaration): an entry of #classVars or #classInstVars read into its
name (a Symbol), its form and its initialisation rule. The form is the Symbol of the declaration
string's first word when that word is a marker — #var ('var Armed': a mutable binding, never
sealed), #local, #dynamic and #once (the forms of §4.9.1 that slice WS-B7.1's syntax brings:
'local Cache := [ Dictionary new ]', 'dynamic Current := nil', 'once Default := [ self new ]') — and
#constant for a bare name ('Count': a constant bound by the class-side initialize and sealed after
it). rule is the source text after := of a local, dynamic or once declaration (a block or a
literal, parenthesised when it is a message, compiled in the class's scope by the back end), or
nil. A value with every field a Symbol or a String."
Class {
	#name : #VariableDeclaration,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #name, #form, #rule ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
VariableDeclaration class >> name: aSymbol form: aForm rule: aStringOrNil [
	^ self basicNew setName: aSymbol form: aForm rule: aStringOrNil; complete
]

{ #category : #'instance creation' }
VariableDeclaration class >> constant: aSymbol [
	"A bare name: a constant binding."
	^ self name: aSymbol form: #constant rule: nil
]

{ #category : #constants }
VariableDeclaration class >> markers [
	"The form markers a declaration string may start with (ADR-014 §2, ADR-021 F.1)."
	^ #(#var #local #dynamic #once)
]

{ #category : #constants }
VariableDeclaration class >> formsWithRules [
	"The forms whose declaration may carry an initialisation rule after :=."
	^ #(#local #dynamic #once)
]

{ #category : #initialization }
VariableDeclaration >> setName: aSymbol form: aForm rule: aStringOrNil [
	name := aSymbol.
	form := aForm.
	rule := aStringOrNil
]

{ #category : #accessing }
VariableDeclaration >> name [
	^ name
]

{ #category : #accessing }
VariableDeclaration >> form [
	"#constant, #var, #local, #dynamic or #once."
	^ form
]

{ #category : #accessing }
VariableDeclaration >> rule [
	"The initialisation rule's source text, or nil."
	^ rule
]

{ #category : #testing }
VariableDeclaration >> isVar [
	^ form == #var
]

{ #category : #testing }
VariableDeclaration >> isConstant [
	^ form == #constant
]

{ #category : #printing }
VariableDeclaration >> printOn: aStream [
	form == #constant ifFalse: [ aStream nextPutAll: form asString; space ].
	aStream nextPutAll: name asString.
	rule isNil ifFalse: [ aStream nextPutAll: ' := '; nextPutAll: rule ]
]
