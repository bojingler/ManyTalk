"The graph node of the allocation rows (spec §4.21–4.23; ADR-018 C): an identity object whose
slots a test grows under allocation leases — a payload, an Array of children and a link to one
other node. The class-side constructors allocate in whatever allocation domain the caller
selected, as every synchronous call does (§4.21.4): payload:children: allocates its child nodes
and their Array too (F-34.3-094), and payload:keeping: stores the reference it is handed, the
constructor of §4.21.7 that tries to retain child-private storage in a destination-owned node
(F-34.3-096). A node holds what it is given; whether a store is admitted is the barrier's
decision (ADR-018 B.4 step 5)."
Class {
	#name : #ConformanceGraphNode,
	#superclass : #IdentityObject,
	#instVars : [ 'payload', 'children', 'link' ],
	#category : 'Conformance-Allocation'
}

{ #category : #'instance creation' }
ConformanceGraphNode class >> payload: anObject [
	"A fresh node holding anObject, allocated in the caller's selected allocation domain."
	^ self new setPayload: anObject
]

{ #category : #'instance creation' }
ConformanceGraphNode class >> payload: anObject children: anInteger [
	"A fresh node with anInteger fresh child nodes (payloads 1 to anInteger) in a fresh Array:
	every object allocated in the caller's selected allocation domain (§4.21.4)."
	| node kids |
	node := self payload: anObject.
	kids := Array new: anInteger.
	1 to: anInteger do: [ :i | kids at: i put: (self payload: i) ].
	node children: kids.
	^ node
]

{ #category : #'instance creation' }
ConformanceGraphNode class >> payload: anObject keeping: aReference [
	"A fresh node whose link is aReference: a constructor retaining what its caller handed it,
	refused before the store when aReference may not be held by the node's owner (§4.21.7)."
	| node |
	node := self payload: anObject.
	node link: aReference.
	^ node
]

{ #category : #initialization }
ConformanceGraphNode >> setPayload: anObject [
	payload := anObject
]

{ #category : #accessing }
ConformanceGraphNode >> payload [
	^ payload
]

{ #category : #accessing }
ConformanceGraphNode >> payload: anObject [
	payload := anObject
]

{ #category : #accessing }
ConformanceGraphNode >> children [
	"The Array of child nodes, or nil."
	^ children
]

{ #category : #accessing }
ConformanceGraphNode >> children: anArray [
	children := anArray
]

{ #category : #accessing }
ConformanceGraphNode >> childAt: anInteger [
	^ children at: anInteger
]

{ #category : #accessing }
ConformanceGraphNode >> childAt: anInteger put: aNode [
	^ children at: anInteger put: aNode
]

{ #category : #accessing }
ConformanceGraphNode >> link [
	^ link
]

{ #category : #accessing }
ConformanceGraphNode >> link: aNode [
	link := aNode
]

{ #category : #printing }
ConformanceGraphNode >> printOn: aStream [
	aStream nextPutAll: 'a ConformanceGraphNode('; print: payload; nextPut: $)
]
