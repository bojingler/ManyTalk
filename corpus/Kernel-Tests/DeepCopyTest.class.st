"deepCopy's pins (D174 (3); slice WS-L1a, its review's should-fix items 1 and 4). The hashed
collections are rebuilt from the deep copies of their members, each placed by its own hash:
Set, Dictionary, IdentitySet, IdentityDictionary, WeakIdentitySet and WeakIdentityKeyDictionary,
keyed by identity-hashed objects (WeakElementFixture), whose copies hash apart from them — a
lookup in the copy finds every copied key and no original one, and the entries survive a
collection, the copied keys held by the copied Array beside them. The referents the caller does
not own are answered as themselves: a region-0 instance, an object of a shared region, a
SharedReference and a Future, the last two also as receivers (protocol objects). Inside a
transaction an object the attempt allocated is the caller's and copied; a deep copy made in an
aborted attempt leaves no trace. Another process's objects are out of the caller's reach — the
ownership rules give it only protocol objects that stand for them (a Process, an ActorReference,
a Future), which deepCopy answers as themselves — so no test holds one. OwnedByCallerTest runs
these cases under TestRunner isolated, each the fork of a TaskScope, whose new objects are its own
(slice WS-K73)."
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

{ #category : #tests }
DeepCopyTest >> testReferentsTheCallerDoesNotOwnAreThemselves [
	"D174 (3): a region-0 instance (the Transcript's façade, and a WeakArray the boot phase made),
	an object of a shared region, a SharedReference and a Future, referents of a copied Array, are
	answered as themselves; the two protocol objects are their own deep copies as receivers too."
	| shared reference future referents copy |
	shared := SharedRegion create allocateDuring: [ OrderedCollection with: 1 ].
	reference := SharedStorage size: 1 initial: nil.
	future := [ 3 ] future.
	referents := Array
		with: Transcript
		with: WeakElementFixture regionZeroArray
		with: shared
		with: reference
		with: future.
	self deny: ((referents copyFrom: 1 to: 3) anySatisfy: [ :each | each isOwnedByCaller ]).
	copy := referents deepCopy.
	self deny: copy == referents.
	1 to: referents size do: [ :index | self assert: (copy at: index) == (referents at: index) ].
	self assert: reference deepCopy == reference.
	self assert: future deepCopy == future.
	self assert: 3 equals: future value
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
