"I am the operator's side of a restoration (TesseraRestorer) in a test that runs the authority's loop in the same process: my client and its channel are the true ones, and where it would wait for an answer, waiting is given a block and steps every machine until the block holds."
Class {
	#name : #TesseraSteppedRestorer,
	#superclass : #TesseraRestorer,
	#instVars : [ 'link', 'waiting' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraSteppedRestorer class >> over: aLink waiting: aBlock [
	^ self new setLink: aLink waiting: aBlock
]

{ #category : #initialization }
TesseraSteppedRestorer >> setLink: aLink waiting: aBlock [
	link := aLink.
	waiting := aBlock
]

{ #category : #private }
TesseraSteppedRestorer >> asking: aBlock [
	^ aBlock value: (TesseraAuthorityClient new setLink: self over: nil)
]

{ #category : #stepping }
TesseraSteppedRestorer >> write: someBytes [
	link write: someBytes
]

{ #category : #stepping }
TesseraSteppedRestorer >> nextPayloadWithin: milliseconds [
	| var payload |
	payload := nil.
	waiting value: [ (payload := link nextPayload) notNil ].
	^ payload
]
