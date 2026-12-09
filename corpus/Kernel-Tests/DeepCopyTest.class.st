"deepCopy's pins (D174 (3) as D180 amends it; slice WS-L1a, its review's should-fix items 1 and 4;
slice WS-K75). The hashed collections are rebuilt from the deep copies of their members, each
placed by its own hash: Set, Dictionary, IdentitySet, IdentityDictionary, WeakIdentitySet and
WeakIdentityKeyDictionary, keyed by identity-hashed objects (WeakElementFixture), whose copies hash
apart from them — a lookup in the copy finds every copied key and no original one, and the entries
survive a collection, the copied keys held by the copied Array beside them. Reading suffices
(D180): a region-0 object and a shared region's object a copied Array holds are copied too, into
the caller's allocation domain, the walk entering one transaction. Answered as themselves, as
referents and as receivers: values, read-only objects, classes, methods, blocks, the protocol
objects (a SharedReference, a Future, a task scope's result), a Kernel-Shared facility and the
system's facilities (Smalltalk, Transcript, Processor). Inside a transaction an object the attempt
allocated is copied; a deep copy made in an aborted attempt leaves no trace. DeepCopyContextTest
runs these cases under TestRunner isolated, each the fork of a TaskScope, and the deep copies of
each kind of execution; SharedCopyTest the deep copies of shared graphs."
Class {
	#name : #DeepCopyTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
DeepCopyTest >> keys [
	"Identity objects hashed by their identity hash, which a copy does not share."
	^ (1 to: 12) asArray collect: [ :each | WeakElementFixture number: each ]
]

{ #category : #support }
DeepCopyTest >> assertDeepCopyOfSet: aSet [
	"Deep-copies aSet beside its elements, held by one Array, so that the copied elements outlive
	a weak set's hold: the copy, of aSet's class, includes every copied element and no original,
	before and after a collection."
	| keys copy copiedKeys copiedSet |
	keys := self keys.
	keys do: [ :each | aSet add: each ].
	copy := (Array with: keys with: aSet) deepCopy.
	copiedKeys := copy at: 1.
	copiedSet := copy at: 2.
	self assert: (Behavior classOf: copiedSet) == (Behavior classOf: aSet).
	self deny: copiedSet == aSet.
	self deny: (copiedKeys at: 1) == (keys at: 1).
	self assert: copiedSet size equals: keys size.
	self assert: (copiedKeys allSatisfy: [ :each | copiedSet includes: each ]).
	self deny: (keys anySatisfy: [ :each | copiedSet includes: each ]).
	self assert: (keys allSatisfy: [ :each | aSet includes: each ]).
	RuntimeDiagnostics collectGarbage.
	self assert: copiedSet size equals: keys size.
	self assert: (copiedKeys allSatisfy: [ :each | copiedSet includes: each ])
]

{ #category : #support }
DeepCopyTest >> assertDeepCopyOfDictionary: aDictionary [
	"Deep-copies aDictionary, which maps each key to an OrderedCollection holding its number,
	beside its keys: the copy, of aDictionary's class, finds every copied key's copied value and
	no original key, before and after a collection."
	| keys copy copiedKeys copied |
	keys := self keys.
	keys do: [ :each | aDictionary at: each put: (OrderedCollection with: each number) ].
	copy := (Array with: keys with: aDictionary) deepCopy.
	copiedKeys := copy at: 1.
	copied := copy at: 2.
	self assert: (Behavior classOf: copied) == (Behavior classOf: aDictionary).
	self assert: copied size equals: keys size.
	self assertEntriesOf: copied at: copiedKeys.
	self deny: (keys anySatisfy: [ :each | copied includesKey: each ]).
	self deny: (copied at: (copiedKeys at: 1)) == (aDictionary at: (keys at: 1)).
	RuntimeDiagnostics collectGarbage.
	self assert: copied size equals: keys size.
	self assertEntriesOf: copied at: copiedKeys
]

{ #category : #support }
DeepCopyTest >> assertEntriesOf: aDictionary at: someKeys [
	someKeys do: [ :each |
		self assert: (aDictionary at: each ifAbsent: [ nil ]) asArray equals: (Array with: each number) ]
]

{ #category : #tests }
DeepCopyTest >> testASetIsRebuiltFromItsCopiedElements [
	self assertDeepCopyOfSet: Set new
]

{ #category : #tests }
DeepCopyTest >> testAnIdentitySetIsRebuiltFromItsCopiedElements [
	self assertDeepCopyOfSet: IdentitySet new
]

{ #category : #tests }
DeepCopyTest >> testAWeakIdentitySetIsRebuiltFromItsCopiedElements [
	self assertDeepCopyOfSet: WeakIdentitySet new
]

{ #category : #tests }
DeepCopyTest >> testADictionaryIsRebuiltFromItsCopiedEntries [
	self assertDeepCopyOfDictionary: Dictionary new
]

{ #category : #tests }
DeepCopyTest >> testAnIdentityDictionaryIsRebuiltFromItsCopiedEntries [
	self assertDeepCopyOfDictionary: IdentityDictionary new
]

{ #category : #tests }
DeepCopyTest >> testAWeakIdentityKeyDictionaryIsRebuiltFromItsCopiedEntries [
	self assertDeepCopyOfDictionary: WeakIdentityKeyDictionary new
]

{ #category : #support }
DeepCopyTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #tests }
DeepCopyTest >> testRegionZeroAndSharedReferentsAreCopied [
	"D180: reading suffices. A region-0 WeakArray the boot made and an OrderedCollection of a shared
	region, referents of an owned Array, are copied — the copies the caller's, no other execution's
	to write, and independent of the originals —, the walk entering one transaction, since the
	graph reaches objects another execution may write."
	| zero shared copy |
	zero := WeakElementFixture regionZeroArray.
	shared := SharedRegion create allocateDuring: [ OrderedCollection with: 1 with: 2 ].
	self assert: (zero basicIsShared and: [ shared basicIsShared ]).
	copy := (Array with: zero with: shared) deepCopy.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self deny: (copy at: 1) == zero.
	self deny: (copy at: 2) == shared.
	self assert: zero size equals: (copy at: 1) size.
	self assert: #(1 2) equals: (copy at: 2) asArray.
	self deny: ((copy at: 1) basicIsShared or: [ (copy at: 2) basicIsShared ]).
	(copy at: 2) add: 3.
	self assert: #(1 2) equals: shared asArray
]

{ #category : #tests }
DeepCopyTest >> testProtocolObjectsAndFacilitiesAreThemselves [
	"Answered as themselves, as referents of a copied Array and as receivers, and never read: a
	SharedReference, a Future and a task scope's result (runtime-protected storage, basicIsInRegion
	false), a block, a SharedDictionary facade, a DynamicBinding (a variable, the caller's) and the
	system's facilities Smalltalk, Transcript and Processor, region-0 objects whose classes answer
	them as their own deep copies (D180)."
	| reference future result referents copy |
	reference := SharedStorage size: 1 initial: nil.
	future := [ 3 ] future.
	result := TaskScope run: [ :scope | | forked | forked := scope fork: [ 4 ]. scope join. forked ].
	referents := Array new: 9.
	referents
		at: 1 put: reference;
		at: 2 put: future;
		at: 3 put: result;
		at: 4 put: [ 5 ];
		at: 5 put: SharedDictionary new;
		at: 6 put: Smalltalk;
		at: 7 put: Transcript;
		at: 8 put: Processor;
		at: 9 put: (DynamicBinding default: 6).
	self deny: (reference basicIsInRegion or: [ result basicIsInRegion ]).
	self assert: (Transcript basicIsInRegion and: [ Transcript basicIsShared ]).
	copy := referents deepCopy.
	self deny: copy == referents.
	1 to: referents size do: [ :index | self assert: (copy at: index) == (referents at: index) ].
	referents do: [ :each | self assert: each deepCopy == each ].
	self assert: 0 equals: (self arrivalsAt: #atomicEntered).
	self assert: 3 equals: future value.
	self assert: 4 equals: result value
]

{ #category : #tests }
DeepCopyTest >> testAnObjectAllocatedInsideAnAttemptIsCopied [
	"Inside a transaction an object the attempt allocated is the caller's (D174 (3)): it is copied
	with what it reaches, and the copy commits with the attempt."
	| result original copy |
	result := Transaction atomic: [
		| made |
		made := OrderedCollection
			with: (OrderedCollection with: 1)
			with: (IdentitySet with: (WeakElementFixture number: 2)).
		Array with: made with: made deepCopy ].
	original := result at: 1.
	copy := result at: 2.
	self deny: copy == original.
	self deny: copy first == original first.
	self assert: copy first asArray equals: #(1).
	self assert: copy last size equals: 1.
	self deny: (copy last includes: original last asArray first).
	self assert: (copy last includes: copy last asArray first)
]

{ #category : #tests }
DeepCopyTest >> testADeepCopyInAnAbortedAttemptLeavesNoTrace [
	"An Error that crosses the boundary aborts the attempt: the deep copy made inside it, stored
	into an object older than the attempt, goes with the store, and the original is unchanged."
	| original holder outcome |
	original := OrderedCollection with: (OrderedCollection with: 1).
	holder := OrderedCollection new.
	outcome := [ Transaction atomic: [ holder add: original deepCopy. Error signal: 'abort' ]. #committed ]
		on: Error
		do: [ :e | #aborted ].
	self assert: outcome equals: #aborted.
	self assert: holder isEmpty.
	self assert: original size equals: 1.
	self assert: original first asArray equals: #(1)
]
