"The node of examples 1, 2, 3, 14 and 29 of spec §33.6 — the borrowedNode of §4.21.1, whose
child slot a structured child stores into: borrowedNode child: Node new. An identity object with
a payload and indexed child slots: childAt:put: writes the receiving slot, which an owner
registers as a one-slot range (OwnedRegion >> registerRangeOf:from:length:) and lends with
BorrowRequest exclusive:, and which a builder holding an allocation lease describes as a
temporary footprint (AllocationLease >> temporaryDisjointRangesOf:specifications:). The
constructors allocate in whatever allocation domain the caller selected, as every synchronous
call does (§4.21.4); a node holds what it is given, and whether a store is admitted is the
barrier's decision (ADR-018 B.4 step 5)."
Class {
	#name : #ExampleGraphNode,
	#superclass : #IdentityObject,
	#type : #variable,
	#instVars : [ 'payload' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleGraphNode class >> payload: anObject [
	"A fresh node without child slots."
	^ self payload: anObject slots: 0
]

{ #category : #'instance creation' }
ExampleGraphNode class >> payload: anObject slots: anInteger [
	"A fresh node holding anObject with anInteger empty child slots, allocated in the caller's
	selected allocation domain."
	^ (self new: anInteger) setPayload: anObject
]

{ #category : #initialization }
ExampleGraphNode >> setPayload: anObject [
	payload := anObject
]

{ #category : #accessing }
ExampleGraphNode >> payload [
	^ payload
]

{ #category : #accessing }
ExampleGraphNode >> childAt: anInteger [
	"The node in child slot anInteger, or nil."
	^ self basicAt: anInteger
]

{ #category : #accessing }
ExampleGraphNode >> childAt: anInteger put: aNode [
	"Store aNode into child slot anInteger: the receiving slot of §4.21.1."
	^ self basicAt: anInteger put: aNode
]

{ #category : #accessing }
ExampleGraphNode >> slotCount [
	^ self basicSize
]

{ #category : #accessing }
ExampleGraphNode >> payloads [
	"The payloads of the receiver and of every node below it, in preorder, as an Array: what a
	test compares after the outermost return."
	| list |
	list := OrderedCollection new.
	self payloadsInto: list.
	^ list asArray
]

{ #category : #private }
ExampleGraphNode >> payloadsInto: aList [
	aList add: payload.
	1 to: self basicSize do: [ :i |
		| child |
		child := self basicAt: i.
		child isNil ifFalse: [ child payloadsInto: aList ] ]
]

{ #category : #printing }
ExampleGraphNode >> printOn: aStream [
	aStream nextPutAll: 'an ExampleGraphNode('; print: payload; nextPut: $)
]
