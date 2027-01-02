"deepCopy's pins (D174 (3) as D180 amends it; slice WS-L1a, its review's should-fix items 1 and 4;
slice WS-K75). The hashed collections are rebuilt from the deep copies of their members, each
placed by its own hash: Set, Dictionary, IdentitySet, IdentityDictionary, WeakIdentitySet and
WeakIdentityKeyDictionary, keyed by identity-hashed objects (WeakElementFixture), whose copies hash
apart from them — a lookup in the copy finds every copied key and no original one, and the entries
survive a collection, the copied keys held by the copied Array beside them. Reading suffices
(D180): a region-0 object and a shared region's object a copied Array holds are copied too, into
the caller's allocation domain, the walk entering one transaction. Answered as themselves, as
referents and as receivers: values, read-only objects, classes, methods, blocks, the protocol
objects (a SharedReference, a Future, a task scope's result), a DynamicBinding and a ProcessLocal
(Exception's tags), a Kernel-Shared facility and the system's facilities (Smalltalk, Transcript,
Processor). A Bag subclass counting by identity and a Set subclass's own slot are copied as their
classes define them. A DeepCopies extension that defers referents (DeepCopyDeferringFixture)
finds each in its record and puts its copy in place. No case counts
checkpoints: TestRunner isolated runs them all in one test of the host's, whose trace is cleared
once (SharedCopyTest counts the transactions). Inside a transaction an object the attempt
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
	self deny: (copy at: 1) == zero.
	self deny: (copy at: 2) == shared.
	self assert: zero size equals: (copy at: 1) size.
	self assert: #(1 2) asArray equals: (copy at: 2) asArray.
	self deny: ((copy at: 1) basicIsShared or: [ (copy at: 2) basicIsShared ]).
	(copy at: 2) add: 3.
	self assert: #(1 2) asArray equals: shared asArray
]

{ #category : #tests }
DeepCopyTest >> testProtocolObjectsAndFacilitiesAreThemselves [
	"Answered as themselves as referents of a copied Array, and never read: a
	SharedReference, a Future and a task scope's result (runtime-protected storage, basicIsInRegion
	false), a block, a SharedDictionary facade, a DynamicBinding (a variable, the caller's) and the
	system's facilities Smalltalk, Transcript and Processor, region-0 objects (D180). Asked
	themselves, the protected runtime objects among them refuse (§28.2), and the others answer
	themselves."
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
	#(5 6 7 9) do: [ :index | self assert: (referents at: index) deepCopy == (referents at: index) ].
	#(1 2 3 4 8) do: [ :index | self should: [ (referents at: index) deepCopy ] raise: ProtectedObjectError ].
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
	self assert: copy first asArray equals: #(1) asArray.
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
	self assert: original first asArray equals: #(1) asArray
]

{ #category : #support }
DeepCopyTest >> deferralGraphOf: markers [
	"An owned graph holding the thirteen WeakElementFixtures of markers in every place a deep copy
	asks DeepCopies for a referent's copy: 1 a named and 2 an indexed slot (a DeepCopyNode), 3 a
	Set member, 4 a Bag member three times, 5 an IdentityDictionary key and 6 a value, 7 a
	Dictionary value, 8 a WeakIdentitySet member, 9 an IdentitySet member, 10 a Dictionary key, 11
	a WeakIdentityKeyDictionary key, 12 and 13 the key and the value of one IdentityDictionary
	entry — and, in slot 7, markers itself, an Array holding all thirteen strongly."
	| node set bag identity dictionary weak identitySet keyed weakKeyed both |
	node := DeepCopyNode new: 2.
	node label: (markers at: 1).
	node basicAt: 1 put: (markers at: 2); basicAt: 2 put: 5.
	set := Set new add: (markers at: 3); add: 7; yourself.
	bag := Bag new add: (markers at: 4) withOccurrences: 3; add: 9; yourself.
	identity := IdentityDictionary new at: (markers at: 5) put: 10; at: #k put: (markers at: 6); yourself.
	dictionary := Dictionary new at: #x put: (markers at: 7); yourself.
	weak := WeakIdentitySet new add: (markers at: 8); yourself.
	identitySet := IdentitySet new add: (markers at: 9); yourself.
	keyed := Dictionary new at: (markers at: 10) put: 11; yourself.
	weakKeyed := WeakIdentityKeyDictionary new at: (markers at: 11) put: 12; yourself.
	both := IdentityDictionary new at: (markers at: 12) put: (markers at: 13); yourself.
	^ { node. set. bag. identity. dictionary. weak. markers. identitySet. keyed. weakKeyed. both }
]

{ #category : #support }
DeepCopyTest >> assertDeferralCopy: copied of: markers [
	"copied is a deep copy of deferralGraphOf: markers: every marker copied once, its copy in each
	of its places and no original anywhere, every other member, count and entry as in the original."
	| copiedMarkers node set bag identity dictionary weak identitySet keyed weakKeyed both |
	copiedMarkers := copied at: 7.
	1 to: 13 do: [ :index |
		self deny: (copiedMarkers at: index) == (markers at: index).
		self assert: index equals: (copiedMarkers at: index) number ].
	node := copied at: 1.
	self assert: node label == (copiedMarkers at: 1).
	self assert: (node basicAt: 1) == (copiedMarkers at: 2).
	self assert: 5 equals: (node basicAt: 2).
	set := copied at: 2.
	self assert: 2 equals: set size.
	self assert: ((set includes: (copiedMarkers at: 3)) and: [ set includes: 7 ]).
	self deny: (set includes: (markers at: 3)).
	bag := copied at: 3.
	self assert: 4 equals: bag size.
	self assert: 3 equals: (bag occurrencesOf: (copiedMarkers at: 4)).
	self assert: 0 equals: (bag occurrencesOf: (markers at: 4)).
	self assert: 1 equals: (bag occurrencesOf: 9).
	identity := copied at: 4.
	self assert: 2 equals: identity size.
	self assert: 10 equals: (identity at: (copiedMarkers at: 5) ifAbsent: [ nil ]).
	self deny: (identity includesKey: (markers at: 5)).
	self assert: (identity at: #k) == (copiedMarkers at: 6).
	dictionary := copied at: 5.
	self assert: 1 equals: dictionary size.
	self assert: (dictionary at: #x) == (copiedMarkers at: 7).
	weak := copied at: 6.
	self assert: (weak includes: (copiedMarkers at: 8)).
	self deny: (weak includes: (markers at: 8)).
	identitySet := copied at: 8.
	self assert: 1 equals: identitySet size.
	self assert: (identitySet includes: (copiedMarkers at: 9)).
	keyed := copied at: 9.
	self assert: 1 equals: keyed size.
	self assert: 11 equals: (keyed at: (copiedMarkers at: 10) ifAbsent: [ nil ]).
	weakKeyed := copied at: 10.
	self assert: 12 equals: (weakKeyed at: (copiedMarkers at: 11) ifAbsent: [ nil ]).
	self assert: nil equals: (weakKeyed at: (markers at: 11) ifAbsent: [ nil ]).
	both := copied at: 11.
	self assert: 1 equals: both size.
	self assert: (both at: (copiedMarkers at: 12) ifAbsent: [ nil ]) == (copiedMarkers at: 13)
]

{ #category : #tests }
DeepCopyTest >> testADeferredPlaceOutlivesAChangeOfTheLayout [
	"Between the walk and afterWalk the class of a copy may get another instance variable (§28.3): an
	extension may wait there for an answer from elsewhere. The records name a variable by its name
	and an indexed slot by its own number, so each copy comes to its place, and beta holds nil."
	| class original markers walk copy |
	class := Behavior primDefine: { #name -> #DeepCopyChangedClass. #superclass -> #IdentityObject. #type -> #variable. #instVars -> #(#alpha) }.
	markers := { WeakElementFixture number: 1. WeakElementFixture number: 2 }.
	original := class basicNew: 2.
	original instVarNamed: #alpha put: (markers at: 1).
	original basicAt: 2 put: (markers at: 2).
	walk := DeepCopyDeferringFixture new.
	walk walk: original.
	Behavior primReshape: { #classes -> { { class. #(#alpha #beta) } }. #layoutEpoch -> RuntimeDiagnostics layoutEpoch }.
	walk afterWalk.
	copy := walk result.
	self assert: 1 equals: (copy instVarNamed: #alpha) number.
	self deny: (copy instVarNamed: #alpha) == (markers at: 1).
	self assert: nil equals: (copy instVarNamed: #beta).
	self assert: nil equals: (copy basicAt: 1).
	self assert: 2 equals: (copy basicAt: 2) number.
	self deny: (copy basicAt: 2) == (markers at: 2).
	self assert: 2 equals: copy basicSize
]

{ #category : #tests }
DeepCopyTest >> testADeferringExtensionPutsEachDeferredReferentInItsPlace [
	"The walk's hook for a class extension (DeepCopies' class comment): DeepCopyDeferringFixture
	defers every WeakElementFixture. Before its afterWalk no marker was sent deepCopyIn: — none is
	a key of the map —, and the walk recorded each place exactly, { copy. role. referent. extra }:
	a variable by what it holds, an indexed slot by its number, a member by its count, a key with the value stored under it and a value
	with the key it is stored under, the entry whose key and value are both deferred with each
	other as stored. Its afterWalk then puts each copy in its place, and its deep copy equals the
	one DeepCopies makes, which defers nothing."
	| markers root plain walk records copy expected extended |
	markers := (1 to: 13) asArray collect: [ :each | WeakElementFixture number: each ].
	root := self deferralGraphOf: markers.
	plain := DeepCopies new.
	plain walk: root.
	self assert: plain deferred isNil.
	self assertDeferralCopy: plain result of: markers.
	self assertDeferralCopy: root deepCopy of: markers.
	walk := DeepCopyDeferringFixture new.
	walk walk: root.
	self deny: (markers anySatisfy: [ :each | walk includesKey: each ]).
	records := walk deferred.
	copy := walk result.
	expected := OrderedCollection new.
	expected
		add: { copy at: 1. #slot. markers at: 1. nil };
		add: { copy at: 1. #slot. markers at: 2. 1 };
		add: { copy at: 2. #member. markers at: 3. 1 };
		add: { copy at: 3. #member. markers at: 4. 3 };
		add: { copy at: 4. #key. markers at: 5. 10 };
		add: { copy at: 4. #value. markers at: 6. #k };
		add: { copy at: 5. #value. markers at: 7. #x };
		add: { copy at: 6. #member. markers at: 8. 1 };
		add: { copy at: 8. #member. markers at: 9. 1 };
		add: { copy at: 9. #key. markers at: 10. 11 };
		add: { copy at: 10. #key. markers at: 11. 12 };
		add: { copy at: 11. #key. markers at: 12. markers at: 13 };
		add: { copy at: 11. #value. markers at: 13. markers at: 12 }.
	1 to: 13 do: [ :index | expected add: { copy at: 7. #slot. markers at: index. index } ].
	self assert: expected size equals: records size.
	expected do: [ :each |
		self assert: (records anySatisfy: [ :record |
			record size = 4
				and: [ (record at: 1) == (each at: 1)
				and: [ (record at: 2) == (each at: 2)
				and: [ (record at: 3) == (each at: 3)
				and: [ (record at: 4) == (each at: 4) or: [ (record at: 4) = (each at: 4) ] ] ] ] ] ]) ].
	walk afterWalk.
	self assertDeferralCopy: walk result of: markers.
	extended := DeepCopyDeferringFixture deepCopyOf: root.
	self assertDeferralCopy: extended of: markers
]

{ #category : #tests }
DeepCopyTest >> testProcessLocalAndDynamicVariablesAreThemselves [
	"A ProcessLocal and a DynamicBinding are variables whose identity is their meaning: deepCopy
	answers them as themselves (D180), so a process's value of one is found through the copy — the
	cell of a class-side local variable, Exception's Tags, included."
	| local previous binding |
	local := (Exception classVariableBindingAt: #Tags) at: 2.
	previous := local value.
	[
		local value: 42.
		self assert: 42 equals: ((Array with: local) deepCopy first) value.
		self assert: local deepCopy == local ]
		ensure: [ local value: previous ].
	self assert: (ProcessLocal default: 3) deepCopy value equals: 3.
	binding := DynamicBinding default: 4.
	binding value: 5 during: [
		self assert: 5 equals: ((Array with: binding) deepCopy first) value ]
]

{ #category : #tests }
DeepCopyTest >> testABagCountingByIdentityKeepsCountingByIdentity [
	"Bag >> deepCopyInto: keeps the counts in a dictionary of its counts' class: a Bag subclass
	counting by identity (DeepCopyIdentityBag) that holds two equal but distinct collections still
	counts two elements in its deep copy."
	| bag copy |
	bag := DeepCopyIdentityBag new.
	bag add: (OrderedCollection with: 1); add: (OrderedCollection with: 1).
	self assert: 2 equals: bag distinctElements.
	copy := bag deepCopy.
	self assert: 2 equals: copy size.
	self assert: 2 equals: copy distinctElements.
	self assert: IdentityDictionary equals: (Behavior classOf: (copy instVarNamed: 'counts'))
]

{ #category : #tests }
DeepCopyTest >> testAnUnfinishedCopyHoldsTheCopiesMadeSoFar [
	"What hangs at a variable may ask the copy that it is to belong to, before that one is complete. It finds the
	copies in the variables in front of its own, and the originals behind it. So a Set or a Dictionary that holds its owner
	files the owner's copy under the right hash where the key stands in front, and a part that looks at the
	key finds the copy of it. With the key behind, both get the original's: that is the walk's order, in which the
	variables are declared."
	| places parts |
	places := {
		{ true. [ :owner | owner behind ]. [ :owner :part | owner behind: part ] }.
		{ false. [ :owner | owner before ]. [ :owner :part | owner before: part ] } }.
	parts := {
		{ [ :owner | Set with: owner ]. [ :set :owner | set includes: owner ] }.
		{ [ :owner | Dictionary new at: owner put: 1; yourself ]. [ :all :owner | all includesKey: owner ] }.
		{ [ :owner | DeepCopyKeyReaderFixture of: owner ]. [ :reader :owner | reader key == owner key ] } }.
	places do: [ :place |
		parts do: [ :each |
			| owner copy |
			owner := DeepCopyKeyFixture new key: DeepCopyGenerationFixture new; yourself.
			(place at: 3) value: owner value: ((each at: 1) value: owner).
			self assert: ((each at: 2) value: ((place at: 2) value: owner) value: owner).
			copy := owner deepCopy.
			self deny: copy key == owner key.
			self assert: (place at: 1) equals: ((each at: 2) value: ((place at: 2) value: copy) value: copy) ] ]
]

{ #category : #tests }
DeepCopyTest >> testASubclasssOwnSlotsOfARebuiltCollectionAreCopied [
	"A Set subclass's own named slot (DeepCopyNotedSet) is copied as a slot when the Set is rebuilt
	from its members' copies, not left aliased to the original's object."
	| set copy |
	set := DeepCopyNotedSet new.
	set add: 3; note: (OrderedCollection with: 1).
	copy := set deepCopy.
	self assert: (copy includes: 3).
	self deny: copy note == set note.
	self assert: #(1) asArray equals: copy note asArray
]
