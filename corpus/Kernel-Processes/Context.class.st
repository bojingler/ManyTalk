"I am the logical view of one method or block activation (spec §28.1): thisContext answers the
current one, and sender walks the logical stack of the executing process, never a physical
worker stack. I am runtime-protected (ADR-005: thisContext produces a lazy context reference),
so every accessor is a primitive. tempAt:put: writes a temporary through the access barrier
and the immutability rule of ADR-004: a store into an argument slot fails with ImmutableError.
A context grants no return or resumption authority; the exception primitives (Kernel-Exceptions)
are the only control transfers.

Reflection on a boundary-invoked closure observes the receiving invocation and its imported
bindings only (§28.1): inside an independent child or a safe-callable invocation, thisContext is
the block's activation over the one-shot environment the capture plan established (ADR-011
D.1), and tempNames answers the names of the bindings imported into that environment — the
omitted source temporaries and the home receiver are not part of it and are not named
(F-34.3-041). tempNames is derived from the compiled block's capture manifest (§6.8.3), which is
why it is a pure read and needs no primitive; the activation's own arguments and temporaries are
reached by position (tempAt:), their names are not recorded in compiled code in M2 (a
contextTempNames primitive would need them, ADR-005)."
Class {
	#name : #Context,
	#superclass : #IdentityObject,
	#category : 'Kernel-Processes'
}

{ #category : #'instance creation' }
Context class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
Context >> sender [
	"The activation that sent the message creating the receiver, or nil at the bottom of the
	logical stack."
	<primitive: #contextSender>
	self primitiveFailed
]

{ #category : #accessing }
Context >> method [
	"The CompiledMethod (or CompiledBlock, for a block activation) being executed."
	<primitive: #contextMethod>
	self primitiveFailed
]

{ #category : #accessing }
Context >> receiver [
	<primitive: #contextReceiver>
	self primitiveFailed
]

{ #category : #accessing }
Context >> pc [
	"The bytecode offset of the next instruction."
	<primitive: #contextPC>
	self primitiveFailed
]

{ #category : #accessing }
Context >> tempAt: index [
	"The index-th argument or temporary of the activation."
	<primitive: #contextTempAt>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #accessing }
Context >> tempAt: index put: anObject [
	"Store into the index-th temporary; an argument slot rejects the store with
	ImmutableError (§6.8.4)."
	<primitive: #contextTempAtPut>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #accessing }
Context >> tempNames [
	"The names of the bindings the activation imported from its lexical environment, as an
	Array of Symbols (§28.1): for a block activation, the immutable bindings and mutable cells of
	its capture manifest, nested blocks included (§6.8.3). Inside a boundary-invoked child these
	are exactly the bindings the capture plan established — a plan name must be a binding the
	block references, nothing else is imported (ADR-011 D.1; F-34.3-041) — so the omitted source
	temporaries and the home receiver are never named. A method activation imports nothing and
	answers an empty Array. The activation's own arguments and temporaries are reached by
	position (tempAt:). Pure: a read of compiled code."
	| code |
	code := self method.
	(code isKindOf: CompiledBlock) ifFalse: [ ^ Array new: 0 ].
	^ code captureManifest allBindingNames
]

{ #category : #accessing }
Context >> selector [
	"The selector of the method being executed; for the activation of a block that of the method the block
	is written in, since a block has none of its own. It is part of what identifies an activation, so it is
	answered after the exit too, and to another process than the activation's (§28.1)."
	^ self homeMethod selector
]

{ #category : #private }
Context >> homeMethod [
	"The CompiledMethod being executed, for a block the one it is written in: code, which says nothing
	about the activation that made the block (home)."
	| code |
	code := self method.
	^ (code isKindOf: CompiledBlock) ifTrue: [ code method ] ifFalse: [ code ]
]

{ #category : #accessing }
Context >> home [
	"The method activation a block activation belongs to; the receiver for a method activation.
	Nil for the body of a child — a future's, a task's, a fork's, a parallel callback's — or of a
	safe callable's invocation, and for the blocks made in it: that activation belongs to the process
	that made the block, and a ^ there signals CannotReturn (§5.4). This is a logical description
	and carries no return authority (§6.8.8)."
	<primitive: #contextHome>
	self primitiveFailed
]

{ #category : #testing }
Context >> isBlockContext [
	^ self home ~~ self
]

{ #category : #printing }
Context >> printOn: aStream [
	"The class of the receiver and the selector, as Array>>do:, after [] in for a block, however deep it is
	nested. The body of a child or of a safe callable has no home, and no receiver either unless the block
	uses self: the class is that of its method then."
	| class |
	(self method isKindOf: CompiledBlock) ifTrue: [ aStream nextPutAll: '[] in ' ].
	class := self home isNil ifTrue: [ self homeMethod methodClass ] ifFalse: [ self receiver class ].
	aStream print: class; nextPutAll: '>>'; nextPutAll: self selector
]

{ #category : #copying }
Context >> deepCopyInto: copies [
	"A context is an activation: its own deep copy (D174 (3))."
	^ self
]

{ #category : #copying }
Context >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
