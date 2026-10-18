"Fixture of ReferenceFreeValueTest (ADR-016 §2): a value of two fields, a payload and the next
link (another link or nil), to build value chains deeper than the boundary walk's MAX_DEPTH (64).
The equality key is the payload alone, so two links that differ only in their next field are
equal whatever their reference-free marks."
Class {
	#name : #ReferenceFreeLinkFixture,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #payload, #next ],
	#equalityKey : [ #payload ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ReferenceFreeLinkFixture class >> payload: anObject next: aLinkOrNil [
	^ self basicNew setPayload: anObject next: aLinkOrNil; complete
]

{ #category : #'instance creation' }
ReferenceFreeLinkFixture class >> chainOf: anInteger payload: anObject [
	"A chain of anInteger links, each holding anObject; answers the outermost link."
	| var link |
	link := nil.
	1 to: anInteger do: [ :index | link := self payload: anObject next: link ].
	^ link
]

{ #category : #initialization }
ReferenceFreeLinkFixture >> setPayload: anObject next: aLinkOrNil [
	payload := anObject.
	next := aLinkOrNil
]

{ #category : #accessing }
ReferenceFreeLinkFixture >> payload [
	^ payload
]

{ #category : #accessing }
ReferenceFreeLinkFixture >> next [
	^ next
]

{ #category : #accessing }
ReferenceFreeLinkFixture >> length [
	"The number of links from the receiver to the end of the chain."
	| var link var count |
	link := self.
	count := 0.
	[ link isNil ] whileFalse: [
		count := count + 1.
		link := link next ].
	^ count
]
