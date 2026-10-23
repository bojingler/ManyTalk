"Operating-system entropy through the entropyBytes primitive (PRIMITIVES.md). Section 30.4: external entropy is an external-effect interface, distinct from any process-local pseudorandom generator. Its only consumer is SessionToken."
Class {
	#name : #SystemEntropy,
	#superclass : #IdentityObject,
	#category : 'Web-Server'
}

{ #category : #primitives }
SystemEntropy class >> bytes: count [
	"A ByteArray of count random bytes from the operating system."
	<primitive: #entropyBytes>
	^ self error: 'no entropy source is available'
]
