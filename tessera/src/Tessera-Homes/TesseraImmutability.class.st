"I carry one of TESSERA §1.1.3's three primitives from the application's code to the turn that runs it: kind is #publish (publishDeeplyImmutable), #copy (deeplyImmutableCopy) or #test (isDeeplyImmutable), object its receiver. The home answers me inside its evaluation's transaction with the primitive's answer (TesseraTurn ask:; TesseraHome >> immutability:in:); a strict query answers #test alone, the others being MutationRequiresRequest. Outside any home the primitives say what they do (§1.1.3, 'Context')."
Class {
	#name : #TesseraImmutability,
	#superclass : #IdentityObject,
	#instVars : [ 'kind', 'object' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraImmutability class >> kind: aSymbol object: anObject [
	^ self new setKind: aSymbol object: anObject
]

{ #category : #accessing }
TesseraImmutability >> kind [
	^ kind
]

{ #category : #accessing }
TesseraImmutability >> object [
	^ object
]

{ #category : #initialization }
TesseraImmutability >> setKind: aSymbol object: anObject [
	kind := aSymbol.
	object := anObject
]

{ #category : #asking }
TesseraImmutability >> outsideTurn [
	"No turn runs here."
	^ nil
]
