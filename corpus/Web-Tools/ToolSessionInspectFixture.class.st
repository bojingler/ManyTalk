"Fixture of the inspector (ADR-021 D.3; slice WS-E8.3): ToolSessionTest's and StagedConformanceTest's inspector legs and tools/browser_check.py --inspect use it in two roles. As an object it is an identity object with two named fields — held, any object, and count, a SmallInteger — and the default printString, which reads neither field, so a holder of an object the inspecting session may not read stays printable and navigable: inspect.fields answers held as not readable, with its handle. As an actor behaviour (Actor spawn: ToolSessionInspectFixture with: …; Object class >> newActorBehaviour: answers a new one) it is a keeper: its keep: turn takes a transfer argument (section 15.11.2) and holds the envelope's root, which is the actor's storage from the envelope's acceptance on (ADR-017 B.4, section 15.2), so the sender's retained alias of that root is another principal's object — OwnershipError for every read of its contents (section 4.2, 34.1), as PrimitiveBarrierTest makes one. A process holds no reference to another process's owned storage outside a borrow (section 7: a process-owned object never crosses a boundary), which is why the inspector's checks take an actor's."
Class {
	#name : #ToolSessionInspectFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'held', 'count' ],
	#category : 'Web-Tools'
}

{ #category : #support }
ToolSessionInspectFixture class >> argumentFor: aBlock [
	"A transfer argument for a new unit: aBlock allocates in its region and answers the root."
	| region root |
	region := OwnedRegion create.
	root := region allocateDuring: aBlock.
	^ TransferArgument root: root unit: (TransferUnit define: region)
]

{ #category : #'instance creation' }
ToolSessionInspectFixture class >> holding: anObject [
	"A holder of anObject, its count 1."
	^ self new setHeld: anObject count: 1
]

{ #category : #initialization }
ToolSessionInspectFixture >> setHeld: anObject count: anInteger [
	held := anObject.
	count := anInteger
]

{ #category : #accessing }
ToolSessionInspectFixture >> held [
	^ held
]

{ #category : #accessing }
ToolSessionInspectFixture >> count [
	^ count
]

{ #category : #keeping }
ToolSessionInspectFixture >> keep: anEnvelope [
	"The keeper actor's turn: hold the root of a transfer envelope, the actor's storage from the envelope's acceptance on (ADR-017 B.4); count the envelopes kept."
	held := anEnvelope root.
	count := (count ifNil: [ 0 ]) + 1
]
