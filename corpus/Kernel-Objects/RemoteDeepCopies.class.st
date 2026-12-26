"I am the map of copies of one deep copy and its walk, as DeepCopies is (Object >> deepCopy, D180;
slice WS-K75), extended on the branch TESSERA for the stand-ins of remote objects (ADR-T01 D.11, the
decisions T53 to T57): a deep copy that meets one walks with me (LocalDeepCopies, with which each
begins), a level1 copy with my subclass RemoteLevel1Copies.

A stand-in's copy is its class's route's (RemoteStandIn >> deepCopyIn:, remoteCopyOf:mode:in:,
mode #inGraph): TESSERA's copies a deeply immutable remote object in and refuses a mutable one
(DeepCopyRefused). The route asks the object's home, which it cannot do inside a transaction
other than a TESSERA turn — sends to actors are refused there —, and the walk of a graph that
reaches an object another execution may write runs inside one transaction (DeepCopies >>
ensureTransaction).
So I defer every stand-in the walk meets (defersCopyOf:), and the walk never asks a route:
- in a slot the stand-in stays as itself during the walk;
- as a member of a rebuilt Set, IdentitySet, WeakIdentitySet or Bag, and as a key of a rebuilt
  dictionary, a placeholder stands for it (RemoteCopyPlaceholder, one for each stand-in, equal to
  nothing but itself), so that the rebuild sends the stand-in neither hash nor =, which it would
  forward to its home;
- as a value of a rebuilt dictionary it stays as itself.
A member or a key that is no stand-in may hold one, or hold what holds one, and hash by it: an Array, an
object of a class with its own =. So I note which copies hold a stand-in, or a copy that does (unfinished),
and the copy of a member or a key that is among them waits for its place, a placeholder of its own in its
stead: it is hashed and compared once no stand-in is left in it, and then found by what it holds. A class
whose own deepCopyInto: sends deepCopyIn: does not ask me for its slots; its copy is unfinished where its
walk has deferred something (noteSince:in:). Every other is placed during the walk, as DeepCopies does, and
where the walk met a stand-in the collections that hold such objects are rehashed at the end (direct): a key
may hash by an object that was walked still when it was stored, since it holds what holds the key. A
collection of a class with its own rule for its keys meets a placeholder only where such a key holds a remote
object.
afterWalk, run once the walk is complete — after the walk's own transaction has returned, or inside
the caller's —, asks each deferred stand-in's route once (deepCopyIn:, so that a stand-in met in
several places gets one copy, and the copy keeps the original's sharing), in the order the walk met
them, and puts the copy in every place the walk kept the stand-in or its placeholder: slots and values
first, then members and keys, those of a collection after those of every other its keys hold (finish:). Outside any
transaction the route then asks the home; inside a TESSERA turn it answers what was staged for the
turn, or the turn is rejected, as for any send to the object; inside an application's transaction
TESSERA's route refuses (#insideTransaction), as the deep copy of a stand-in does there: a deep copy
resolves only deeply immutable remote objects, outside a transaction or from a turn's staged copies
(the administrator's option 1, ADR-T01 D.11). An application that needs more writes its own copy.

An extension of DeepCopies that defers referents of its own (its defersCopyOf: and afterWalk) goes on
working: I ask it for every referent that is no stand-in, and its afterWalk runs after mine, with its
own records in deferred, which name the copies where a stand-in was a key or a value beside the
referent. Where it goes on walking with me and meets stand-ins again, they are copied after it.

defersCopyOf: sends a referent's class one message (describesRemoteObjects, false but for
RemoteObject's subclasses) and a remote object one more (isRemote, which a stand-in answers from its
own protocol). A copy the route answers is put in
place as it is: an equality Set or Bag that holds two remote objects whose copies are equal ends
with one of them, as a rebuild of copies that are equal does."
Class {
	#name : #RemoteDeepCopies,
	#superclass : #DeepCopies,
	#instVars : [ 'placeholders', 'unfinished', 'waiting', 'direct' ],
	#category : 'Kernel-Objects'
}

{ #category : #hooks }
RemoteDeepCopies >> defersCopyOf: anObject [
	"A stand-in, or what an extension of DeepCopies defers (DeepCopies >> defersCopyOf:)."
	^ (self defersStandIn: anObject) or: [ super defersCopyOf: anObject ]
]

{ #category : #hooks }
RemoteDeepCopies >> defersStandIn: anObject [
	"Whether anObject is a stand-in, whose copy waits for the end of the walk; my subclass
	RemoteLevel1Copies keeps each as itself."
	^ self isStandIn: anObject
]

{ #category : #testing }
RemoteDeepCopies >> isStandIn: anObject [
	"Whether anObject is a stand-in of a remote object: an object of a subclass of RemoteObject,
	asked of its class without a message to anObject, that answers isRemote true, as a stand-in
	does from its own protocol and a resident does not (RemoteObject >> isRemote)."
	^ (Behavior classOf: anObject) describesRemoteObjects and: [ anObject isRemote ]
]

{ #category : #walking }
RemoteDeepCopies >> copyOfMember: anObject occurrences: anInteger of: aCopy [
	"As DeepCopies': the object to add anInteger times to aCopy, a collection the walk is
	rebuilding, for anObject, a member of the original. For a stand-in, recorded as { aCopy.
	#member. anObject. anInteger }, its placeholder, which aCopy hashes and compares as itself; for
	an object whose copy is unfinished a placeholder that holds the copy, recorded as { aCopy.
	#member. the placeholder. anInteger } once anObject is walked."
	| stored |
	(self defersStandIn: anObject) ifTrue: [
		self defer: anObject as: #member extra: anInteger in: aCopy.
		self note: anObject in: aCopy.
		^ self placeholderOf: anObject ].
	(super defersCopyOf: anObject) ifTrue: [
		self defer: anObject as: #member extra: anInteger in: aCopy.
		^ anObject ].
	stored := self placeFor: (self walked: anObject) in: aCopy.
	(self isPlaceholder: stored) ifTrue: [ self defer: stored as: #member extra: anInteger in: aCopy ].
	^ stored
]

{ #category : #private }
RemoteDeepCopies >> copyOf: anObject as: aRole extra: anExtra in: aCopy [
	"As DeepCopies', for a slot: anObject's deep copy, or anObject itself, recorded, when defersCopyOf:
	answers true. aCopy is unfinished where that is a stand-in or an unfinished copy."
	| before copied |
	before := self deferredCount.
	copied := super copyOf: anObject as: aRole extra: anExtra in: aCopy.
	copied == anObject ifFalse: [ self noteSince: before in: copied ].
	((self isUnfinished: copied) or: [ copied == anObject and: [ self defersStandIn: anObject ] ]) ifTrue: [ self note: copied in: aCopy ].
	^ copied
]

{ #category : #walking }
RemoteDeepCopies >> copyOfKey: aKey value: aValue into: aDictionary [
	"As DeepCopies': store in aDictionary, a dictionary the walk is rebuilding, the copy of the
	original's entry aKey -> aValue. A key that is a stand-in, or whose copy is unfinished, is stored
	as its placeholder, which aDictionary hashes and compares as itself, recorded as { aDictionary.
	#key. aKey, or the placeholder that holds its copy. the value stored }; a value that is a stand-in
	is stored as itself, recorded as { aDictionary. #value. aValue. the key stored }, a placeholder
	where the key has one."
	| isStandIn storedKey valueDeferred storedValue |
	isStandIn := self defersStandIn: aKey.
	(isStandIn not and: [ super defersCopyOf: aKey ]) ifTrue: [
		^ super copyOfKey: aKey value: aValue into: aDictionary ].
	storedKey := isStandIn
		ifTrue: [ self placeholderOf: aKey ]
		ifFalse: [ self placeFor: (self walked: aKey) in: aDictionary ].
	isStandIn ifTrue: [ self note: aKey in: aDictionary ].
	valueDeferred := self defersCopyOf: aValue.
	storedValue := valueDeferred ifTrue: [ aValue ] ifFalse: [ self walked: aValue ].
	((self isUnfinished: storedValue) or: [ valueDeferred and: [ self defersStandIn: aValue ] ]) ifTrue: [ self note: storedValue in: aDictionary ].
	(self isPlaceholder: storedKey) ifTrue: [
		self defer: (isStandIn ifTrue: [ aKey ] ifFalse: [ storedKey ]) as: #key extra: storedValue in: aDictionary ].
	valueDeferred ifTrue: [ self defer: aValue as: #value extra: storedKey in: aDictionary ].
	aDictionary at: storedKey put: storedValue
]

{ #category : #testing }
RemoteDeepCopies >> isUnfinished: aCopy [
	"Whether aCopy holds a stand-in that waits for its copy, or a copy that does (note:in:), as far as the
	walk has seen it: not by a part that is walked still, since it holds what holds aCopy (direct)."
	^ unfinished notNil and: [ unfinished includesKey: aCopy ]
]

{ #category : #private }
RemoteDeepCopies >> note: aPart in: aCopy [
	"aCopy holds aPart, a stand-in that waits for its copy or an unfinished copy."
	unfinished isNil ifTrue: [ unfinished := IdentityDictionary new ].
	(unfinished at: aCopy ifAbsent: [ unfinished at: aCopy put: OrderedCollection new ]) add: aPart
]

{ #category : #private }
RemoteDeepCopies >> placeFor: aCopy in: aCollection [
	"What aCollection, a collection the walk rebuilds, stores for aCopy, a member's or a key's copy: a
	placeholder that holds it where it is unfinished, else itself, aCollection noted in direct unless
	aCopy is a value."
	(self isUnfinished: aCopy) ifFalse: [
		(Behavior isValueClass: (Behavior classOf: aCopy)) ifFalse: [
			direct isNil ifTrue: [ direct := IdentitySet new ].
			direct add: aCollection ].
		^ aCopy ].
	self note: aCopy in: aCollection.
	^ RemoteCopyPlaceholder holding: aCopy
]

{ #category : #testing }
RemoteDeepCopies >> isPlaceholder: anObject [
	^ (Behavior classOf: anObject) == RemoteCopyPlaceholder
]

{ #category : #testing }
RemoteDeepCopies >> isMine: aRecord [
	"Whether I put aRecord's referent in its place, a stand-in or a copy that waits, rather than an
	extension of DeepCopies."
	^ (self isPlaceholder: (aRecord at: 3)) or: [ self isStandIn: (aRecord at: 3) ]
]

{ #category : #hooks }
RemoteDeepCopies >> afterWalk [
	"The stand-ins' copies put in place (replaceStandIns), then what an extension of DeepCopies does
	with the records that are its own. What it walks with me may defer stand-ins again: then both once
	more, with the records that are new, until no stand-in is left."
	| var seen |
	seen := nil.
	[ self replaceStandIns.
	seen := self deferred isNil ifFalse: [ IdentitySet withAll: self deferred ].
	super afterWalk.
	self deferred notNil and: [ self deferred anySatisfy: [ :record | self isMine: record ] ] ] whileTrue: [
		seen isNil ifFalse: [
			deferred := self deferred reject: [ :record | seen includes: record ] ] ]
]

{ #category : #private }
RemoteDeepCopies >> replaceStandIns [
	"Each deferred stand-in's copy, asked of its route once, in the order the walk met them. What a copy
	that the route answers inside a TESSERA turn defers, which is walked with me too (the staged copy's
	deepCopyIn:), is asked after. When nothing is left to ask, the copies are put in place: in slots and
	as values first, then as members and keys, which are hashed by what they hold, collection by
	collection (finish:); last, the collections in direct are rehashed. What else was deferred stays in
	deferred, in its order, each record naming what is stored now: the copy, where a stand-in was the key
	or the value beside its referent."
	| others placed |
	others := OrderedCollection new.
	placed := OrderedCollection new.
	waiting := IdentityDictionary new.
	[ self deferred notNil ] whileTrue: [
		| records mine |
		records := self deferred.
		deferred := nil.
		mine := records select: [ :record | self isMine: record ].
		mine do: [ :record |
			self replacementIn: record.
			(self isPlacedByHash: record)
				ifTrue: [ (waiting at: (record at: 1) ifAbsent: [ waiting at: (record at: 1) put: OrderedCollection new ]) add: record ]
				ifFalse: [ placed add: record ] ].
		others addAll: (records reject: [ :record | self isMine: record ]) ].
	placed do: [ :record | self replace: record ].
	waiting keys do: [ :each | self finish: each ].
	(direct notNil and: [ placed notEmpty or: [ waiting notEmpty ] ]) ifTrue: [ direct do: [ :each | each rehash ] ].
	direct := nil.
	unfinished := nil.
	waiting := nil.
	others isEmpty ifTrue: [ ^ self ].
	others do: [ :record |
		(record at: 2) == #value ifTrue: [ record at: 4 put: (self keyStoredFor: (record at: 4)) ].
		((record at: 2) == #key and: [ self isStandIn: (record at: 4) ]) ifTrue: [ record at: 4 put: ((record at: 4) deepCopyIn: self) ] ].
	deferred := others
]

{ #category : #private }
RemoteDeepCopies >> finish: aCopy [
	"Place the members and the keys of aCopy that wait, once those of every collection that aCopy holds,
	itself or in its parts, are placed: a key hashes by what it holds. Each copy once, so that a cycle
	ends."
	| parts |
	parts := unfinished at: aCopy ifAbsent: [ ^ self ].
	unfinished removeKey: aCopy.
	parts do: [ :part | self finish: ((self isStandIn: part) ifTrue: [ part deepCopyIn: self ] ifFalse: [ part ]) ].
	(waiting at: aCopy ifAbsent: [ ^ self ]) do: [ :record | self replace: record ]
]

{ #category : #private }
RemoteDeepCopies >> isPlacedByHash: aRecord [
	"Whether aRecord names a member or a key, rather than a slot or a value."
	^ (aRecord at: 2) == #member or: [ (aRecord at: 2) == #key ]
]

{ #category : #private }
RemoteDeepCopies >> replacementIn: aRecord [
	"The object that takes the place aRecord names: the copy a placeholder holds, or the stand-in's
	copy, its route's, which is asked once (deepCopyIn:)."
	| referent |
	referent := aRecord at: 3.
	^ (self isPlaceholder: referent) ifTrue: [ referent copyIn: self ] ifFalse: [ referent deepCopyIn: self ]
]

{ #category : #private }
RemoteDeepCopies >> placeholderOf: aStandIn [
	"The placeholder that stands for aStandIn in the collections this walk rebuilds, one for each
	stand-in."
	placeholders isNil ifTrue: [ placeholders := IdentityDictionary new ].
	^ placeholders
		at: aStandIn
		ifAbsent: [ placeholders at: aStandIn put: (RemoteCopyPlaceholder for: aStandIn) ]
]

{ #category : #private }
RemoteDeepCopies >> replace: aRecord [
	"Put the copy of aRecord's referent where aRecord says the walk kept the stand-in or a
	placeholder: a slot by its number, a value under the key it was stored under, which is in its place
	still, a member by its count, a key with the value stored under it now."
	| copy role extra replacement placeholder |
	copy := aRecord at: 1.
	role := aRecord at: 2.
	extra := aRecord at: 4.
	replacement := self replacementIn: aRecord.
	role == #slot ifTrue: [ ^ self store: replacement inSlot: extra of: copy ].
	role == #value ifTrue: [ ^ copy at: extra put: replacement ].
	placeholder := (self isPlaceholder: (aRecord at: 3))
		ifTrue: [ aRecord at: 3 ]
		ifFalse: [ self placeholderOf: (aRecord at: 3) ].
	role == #member ifTrue: [
		extra timesRepeat: [ copy remove: placeholder ].
		extra = 1
			ifTrue: [ copy add: replacement ]
			ifFalse: [ copy add: replacement withOccurrences: extra ].
		^ self ].
	role == #key ifTrue: [ | value |
		value := copy at: placeholder.
		copy removeKey: placeholder.
		copy at: replacement put: value.
		^ self ].
	self error: 'a deferred record of an unknown role'
]

{ #category : #private }
RemoteDeepCopies >> keyStoredFor: aKey [
	"The key an entry recorded under aKey is stored under once the keys are in place: the copy aKey
	stands for when aKey is a placeholder, else aKey."
	^ (self isPlaceholder: aKey) ifTrue: [ aKey copyIn: self ] ifFalse: [ aKey ]
]

{ #category : #private }
RemoteDeepCopies >> store: anObject inSlot: index of: aCopy [
	"Slots numbered from 1 over the named ones, then on over the indexed ones (DeepCopies >>
	copyOf:inSlot:of:)."
	| named |
	named := (Behavior classOf: aCopy) instSize.
	index <= named
		ifTrue: [ aCopy instVarAt: index put: anObject ]
		ifFalse: [ aCopy basicAt: index - named put: anObject ]
]

{ #category : #private }
RemoteDeepCopies >> deferredCount [
	"How many records the walk has deferred since the last round (replaceStandIns)."
	^ self deferred isNil ifTrue: [ 0 ] ifFalse: [ self deferred size ]
]

{ #category : #private }
RemoteDeepCopies >> walked: anObject [
	"anObject's deep copy, noted as unfinished where its walk has deferred a stand-in and no hook of mine
	was asked for the slot: a class whose deepCopyInto: sends deepCopyIn: itself."
	| before copied |
	before := self deferredCount.
	copied := anObject deepCopyIn: self.
	copied == anObject ifFalse: [ self noteSince: before in: copied ].
	^ copied
]

{ #category : #private }
RemoteDeepCopies >> noteSince: anInteger in: aCopy [
	"aCopy, whose walk has just ended, is unfinished where the walk has deferred a stand-in or a waiting copy
	since anInteger records were there and no hook has noted it: the copies those records name are its parts."
	(self deferredCount = anInteger or: [ self isUnfinished: aCopy ]) ifTrue: [ ^ self ].
	anInteger + 1 to: self deferredCount do: [ :index | | record |
		record := self deferred at: index.
		(self isMine: record) ifTrue: [ self note: (record at: 1) in: aCopy ] ]
]
