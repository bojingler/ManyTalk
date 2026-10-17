"I am the arbitrary-precision representation of Integers outside the SmallInteger range, of
either sign: one class rather than LargePositiveInteger and LargeNegativeInteger, because the
sign split of other Smalltalks exists to serve numbered two's-complement primitives, while the
integerArithmetic primitive here handles sign itself and the privileged numeric domain makes the
representation invisible to equality and hashing. The runtime normalises every result that fits
back into a SmallInteger, so a LargeInteger never holds a small value."
Class {
	#name : #LargeInteger,
	#superclass : #Integer,
	#kind : #value,
	#domain : #numeric,
	#type : #variableByte,
	#category : 'Kernel-Numbers'
}

{ #category : #testing }
LargeInteger >> isSmallInteger [
	^ false
]
