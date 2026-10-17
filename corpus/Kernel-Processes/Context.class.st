"I am the logical view of one method or block activation (spec §28.1): thisContext answers the
current one, and sender walks the logical stack of the executing process, never a physical
worker stack. I am runtime-protected (ADR-005: thisContext produces a lazy context reference),
so every accessor is a primitive. tempAt:put: writes a temporary through the access barrier
and the immutability rule of ADR-004: a store into an argument slot fails with ImmutableError.
A context grants no return or resumption authority; the exception primitives (Kernel-Exceptions)
are the only control transfers."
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
Context >> selector [
	^ self method selector
]

{ #category : #accessing }
Context >> home [
	"The method activation a block activation belongs to; the receiver for a method activation.
	This is a logical description and carries no return authority (§6.8.8)."
	<primitive: #contextHome>
	self primitiveFailed
]

{ #category : #testing }
Context >> isBlockContext [
	^ self home ~~ self
]

{ #category : #printing }
Context >> printOn: aStream [
	aStream print: self receiver class; nextPutAll: '>>'; nextPutAll: self selector
]
