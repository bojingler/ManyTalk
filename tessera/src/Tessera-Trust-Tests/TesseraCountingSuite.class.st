"I am the suite of the trust tests (TesseraDigestSuite) that counts what it is asked to do (TM7's slice 7i): signatures and verifications, in two shared cells, so that a test says what a request costs whoever answers it, in whatever process. costOf: answers both for a block. Whoever holds the same instance, or a copy of it, counts into the same cells; new makes an instance with cells of its own."
Class {
	#name : #TesseraCountingSuite,
	#superclass : #TesseraDigestSuite,
	#kind : #value,
	#fields : [ #cells ],
	#equalityKey : [ #cells ],
	#category : 'Tessera-Trust-Tests'
}

{ #category : #'instance creation' }
TesseraCountingSuite class >> new [
	^ self basicNew setNumber: 1; setCells: (SharedStorage size: 2 initial: 0); complete
]

{ #category : #counting }
TesseraCountingSuite >> costOf: aBlock [
	"{ signatures. verifications } made under me while aBlock ran."
	| signed verified |
	signed := cells at: 1.
	verified := cells at: 2.
	aBlock value.
	^ { (cells at: 1) - signed. (cells at: 2) - verified }
]

{ #category : #initialization }
TesseraCountingSuite >> setCells: aStorage [
	cells := aStorage
]

{ #category : #signatures }
TesseraCountingSuite >> sign: aTbs context: aContextString key: aKeyName [
	cells at: 1 put: (cells at: 1) + 1.
	^ super sign: aTbs context: aContextString key: aKeyName
]

{ #category : #signatures }
TesseraCountingSuite >> verify: aSignature of: aTbs context: aContextString publicKey: aPublicKey [
	cells at: 2 put: (cells at: 2) + 1.
	^ super verify: aSignature of: aTbs context: aContextString publicKey: aPublicKey
]
