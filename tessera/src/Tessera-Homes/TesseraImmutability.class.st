"I carry one of TESSERA §1.1.3's three primitives from the application's code to the turn that runs it: kind is #publish (publishDeeplyImmutable), #copy (deeplyImmutableCopy) or #test (isDeeplyImmutable), object its receiver. The home's evaluation handles me inside its transaction and resumes me with the primitive's answer (TesseraHome >> immutability:in:); a strict query handles #test alone, the others being MutationRequiresRequest. A notification is dynamically scoped, so I need no class-side state: outside any home nobody handles me, and the primitives say what they do then (§1.1.3, 'Context')."
Class {
	#name : #TesseraImmutability,
	#superclass : #Notification,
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
