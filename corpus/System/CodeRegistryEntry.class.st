"I am one owner's part of the dependency registry (CodeRegistry; ADR-035 K.2; slice WS-MV1): the owner's CodeDependent, its registrations — each CodeAspect with { base. implicit. stamp }, the stream's seq it was read at, whether a read made it rather than a watch, and when it was registered or refreshed —, and how its target is told. Only the notifier's turns use me (CodeRegistry's class comment).

A queue target is told by puts that never wait: a change as the triple { aKind. aSystemChange. aCodeAspect }, a drop as { #dropped. n. nil }, both read-only Arrays, a view's with its view after them (the review of slice WS-MV1, m4); it keeps its last place for a gap mark, so that a notice it has no room for is marked at once; what does not fit is counted (gaps) and told by an Integer gap mark put before the next item, or at the next flush, as soon as there is room — ServiceSubscribers' counting queues' rule. An actor target is sent update:with:from: one way; an actor no longer accepting ends the owner's registrations (deliver:aspect: and its kin answer false), one whose mailbox rejects misses that notice."
Class {
	#name : #CodeRegistryEntry,
	#superclass : #IdentityObject,
	#instVars : [ 'dependent', 'queue', 'gaps', 'registrations', 'manyWaiting', 'manyPut' ],
	#category : 'System'
}

{ #category : #'instance creation' }
CodeRegistryEntry class >> on: aCodeDependent [
	^ self basicNew setDependent: aCodeDependent
]

{ #category : #initialization }
CodeRegistryEntry >> setDependent: aCodeDependent [
	dependent := aCodeDependent.
	queue := aCodeDependent isActor ifTrue: [ nil ] ifFalse: [ SharedQueue on: aCodeDependent target ].
	gaps := 0.
	manyPut := false.
	registrations := Dictionary new
]

{ #category : #accessing }
CodeRegistryEntry >> retarget: aCodeDependent [
	"The owner registered again, perhaps with another target or limit: the latest dependent stands."
	aCodeDependent = dependent ifTrue: [ ^ self ].
	aCodeDependent target = dependent target ifFalse: [
		queue := aCodeDependent isActor ifTrue: [ nil ] ifFalse: [ SharedQueue on: aCodeDependent target ].
		gaps := 0 ].
	dependent := aCodeDependent
]

{ #category : #accessing }
CodeRegistryEntry >> owner [
	^ dependent owner
]

{ #category : #accessing }
CodeRegistryEntry >> key [
	"The dependent's key: its owner, and its view when it has one."
	^ dependent key
]

{ #category : #accessing }
CodeRegistryEntry >> limit [
	^ dependent limit
]

{ #category : #accessing }
CodeRegistryEntry >> size [
	"How many registrations the owner holds."
	^ registrations size
]

{ #category : #accessing }
CodeRegistryEntry >> aspects [
	"The aspects the owner registered, as an Array."
	^ registrations keys asArray
]

{ #category : #accessing }
CodeRegistryEntry >> includes: anAspect [
	^ registrations includesKey: anAspect
]

{ #category : #accessing }
CodeRegistryEntry >> registrationOf: anAspect [
	"{ base. implicit. stamp }, or nil."
	^ registrations at: anAspect ifAbsent: [ nil ]
]

{ #category : #accessing }
CodeRegistryEntry >> covers: anAspect [
	"Whether a whole class the owner registered covers anAspect, a part of that class."
	^ anAspect isOfClass and: [ registrations includesKey: anAspect coarse ]
]

{ #category : #registering }
CodeRegistryEntry >> register: anAspect base: aBase implicit: aBoolean stamp: aStamp [
	"Register anAspect, or refresh its registration: the later base, explicit if either is, the new stamp."
	| info |
	info := registrations at: anAspect ifAbsent: [ nil ].
	info isNil ifTrue: [ ^ registrations at: anAspect put: (Array with: aBase with: aBoolean with: aStamp) ].
	info at: 1 put: ((info at: 1) max: aBase).
	info at: 2 put: ((info at: 2) and: [ aBoolean ]).
	info at: 3 put: aStamp
]

{ #category : #registering }
CodeRegistryEntry >> remove: anAspect [
	registrations removeKey: anAspect ifAbsent: [ nil ]
]

{ #category : #registering }
CodeRegistryEntry >> rebase: someAspects to: aSeq [
	"The owner's own change re-bases the registrations it touched (K.2)."
	someAspects do: [ :each | | info |
		info := registrations at: each ifAbsent: [ nil ].
		info isNil ifFalse: [ info at: 1 put: ((info at: 1) max: aSeq) ] ]
]

{ #category : #registering }
CodeRegistryEntry >> coarsen: someParts into: aWholeClass stamp: aStamp [
	"Replace someParts, registrations of one class's parts, by aWholeClass: the oldest base, implicit only if every part was, the new stamp."
	| var base var implicit |
	base := nil.
	implicit := true.
	(registrations at: aWholeClass ifAbsent: [ nil ]) ifNotNil: [ :info |
		base := info at: 1.
		implicit := info at: 2 ].
	someParts do: [ :each | | info |
		info := registrations removeKey: each.
		base := base isNil ifTrue: [ info at: 1 ] ifFalse: [ base min: (info at: 1) ].
		implicit := implicit and: [ info at: 2 ] ].
	registrations at: aWholeClass put: (Array with: base with: implicit with: aStamp)
]

{ #category : #registering }
CodeRegistryEntry >> oldest [
	"The registration a bounded registry drops first: the oldest implicit one, else the oldest of all."
	| var oldest var oldestImplicit |
	oldest := nil.
	oldestImplicit := nil.
	registrations keysAndValuesDo: [ :aspect :info |
		(oldest isNil or: [ (info at: 3) < ((registrations at: oldest) at: 3) ]) ifTrue: [ oldest := aspect ].
		((info at: 2) and: [ oldestImplicit isNil or: [ (info at: 3) < ((registrations at: oldestImplicit) at: 3) ] ])
			ifTrue: [ oldestImplicit := aspect ] ].
	^ oldestImplicit ifNil: [ oldest ]
]

{ #category : #telling }
CodeRegistryEntry >> deliver: aSystemChange aspect: anAspect [
	"Tell the target of aSystemChange, from anAspect; false when the target's actor is gone."
	queue isNil ifTrue: [ ^ self send: anAspect kind with: aSystemChange from: anAspect ].
	(aSystemChange isOneOfMany and: [ dependent isWorkspace ]) ifTrue: [ ^ self putOneOfMany: { anAspect kind. aSystemChange. anAspect } asReadOnlyCopy ].
	dependent view isNil ifTrue: [ ^ self put: { anAspect kind. aSystemChange. anAspect } asReadOnlyCopy ].
	^ self put: { anAspect kind. aSystemChange. anAspect. dependent view } asReadOnlyCopy
]

{ #category : #telling }
CodeRegistryEntry >> tellDropped: anInteger [
	"Tell the target that the bounded registry dropped anInteger of the owner's registrations."
	queue isNil ifTrue: [ ^ self send: #dropped with: anInteger from: nil ].
	dependent view isNil ifTrue: [ ^ self put: { #dropped. anInteger. nil } asReadOnlyCopy ].
	^ self put: { #dropped. anInteger. nil. dependent view } asReadOnlyCopy
]

{ #category : #telling }
CodeRegistryEntry >> gap: anInteger [
	"Tell the target that anInteger notices could not be told: a gap mark."
	queue isNil ifTrue: [ ^ self send: #gap with: anInteger from: nil ].
	gaps := gaps + anInteger.
	self putGap.
	^ true
]

{ #category : #telling }
CodeRegistryEntry >> putGap [
	"Put the pending gap mark when there is one and room for it."
	(queue isNil or: [ gaps = 0 or: [ queue isFull ] ]) ifTrue: [ ^ self ].
	[ queue nextPut: gaps. gaps := 0 ] on: Error do: [ :error | error return: nil ]
]

{ #category : #telling }
CodeRegistryEntry >> flush [
	"Put what waits for room: the gap mark, and after it the record of many (putOneOfMany:)."
	self putGap.
	(manyWaiting isNil or: [ gaps > 0 or: [ self hasNoRoom ] ]) ifTrue: [ ^ self ].
	[ queue nextPut: manyWaiting. manyWaiting := nil ] on: Error do: [ :error | error return: nil ]
]

{ #category : #telling }
CodeRegistryEntry >> putOneOfMany: anItem [
	"Put anItem, one of many files that changed on disk at once. The workspace makes one notice of them all, so one in its queue is enough, and the room is for what others change. While one is there, or there is no room, anItem waits for the next flush in
	place of the one that waits already. It is no gap, which would say that somebody's change could not be told."
	self putGap.
	queue isEmpty ifTrue: [ manyPut := false ].
	(manyPut or: [ gaps > 0 or: [ self hasNoRoom ] ]) ifTrue: [
		manyWaiting := anItem.
		^ true ].
	[ queue nextPut: anItem. manyPut := true ] on: Error do: [ :error | error return: (manyWaiting := anItem) ].
	^ true
]

{ #category : #telling }
CodeRegistryEntry >> put: anItem [
	"Put anItem on the target queue without waiting, after its pending gap mark; a full queue misses it and counts it."
	self putGap.
	(gaps > 0 or: [ self hasNoRoom ]) ifTrue: [
		gaps := gaps + 1.
		self putGap.
		^ true ].
	[ queue nextPut: anItem ] on: Error do: [ :error | error return: (gaps := gaps + 1) ].
	^ true
]

{ #category : #telling }
CodeRegistryEntry >> hasNoRoom [
	"Whether a notice does not fit: the queue keeps its last place for a gap mark (ServiceSubscribers' counting queues' rule), so that the notice it has no room for is marked at once."
	queue capacity <= 1 ifTrue: [ ^ queue isFull ].
	^ queue size >= (queue capacity - 1)
]

{ #category : #telling }
CodeRegistryEntry >> send: aKind with: aParameter from: aModel [
	"update: aKind with: aParameter from: aModel to the target actor, one way; false when it is gone."
	^ [ dependent target send: #update:with:from: withArguments: (Array with: aKind with: aParameter with: aModel).
		true ]
			on: ActorUnavailable
			do: [ :error | error return: false ]
			on: Error
			do: [ :error | error return: true ]
]

{ #category : #printing }
CodeRegistryEntry >> printOn: aStream [
	aStream nextPutAll: 'a CodeRegistryEntry('; nextPutAll: self owner; space; print: self size; nextPut: $)
]
