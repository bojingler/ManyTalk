"I am the executable form of a block literal: bytecode and literals, my arity, and the
compiler-established capture manifest (spec §6.8.3) that boundary invocation and safe-callable
construction validate against. I am a literal of my enclosing CompiledMethod and
runtime-protected; the accessors are primitives."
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

{ #category : #testing }
CompiledBlock >> hasNonLocalReturn [
	"Whether a ^ occurs lexically in the block body or a nested block (§6.9.6)."
	^ self captureManifest hasNonLocalReturn
]

{ #category : #printing }
CompiledBlock >> printOn: aStream [
	aStream nextPutAll: 'a CompiledBlock in '; print: self method
]
