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
afterWalk, run once the walk is complete — after the walk's own transaction has returned, or inside
the caller's —, asks each deferred stand-in's route once (deepCopyIn:, so that a stand-in met in
several places gets one copy, and the copy keeps the original's sharing) and puts the copy in every
place the walk kept the stand-in or its placeholder, in the order the walk met them. Outside any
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
	#instVars : [ 'placeholders' ],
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
	#member. anObject. anInteger }, its placeholder, which aCopy hashes and compares as itself."
	(self defersStandIn: anObject) ifTrue: [
		self defer: anObject as: #member extra: anInteger in: aCopy.
		^ self placeholderOf: anObject ].
	(super defersCopyOf: anObject) ifFalse: [ ^ anObject deepCopyIn: self ].
	self defer: anObject as: #member extra: anInteger in: aCopy.
	^ anObject
]

{ #category : #walking }
RemoteDeepCopies >> copyOfKey: aKey value: aValue into: aDictionary [
	"As DeepCopies': store in aDictionary, a dictionary the walk is rebuilding, the copy of the
	original's entry aKey -> aValue. A key that is a stand-in is stored as its placeholder, which
	aDictionary hashes and compares as itself, recorded as { aDictionary. #key. aKey. the value
	stored }; a value that is a stand-in is stored as itself, recorded as { aDictionary. #value.
	aValue. the key stored }, its placeholder when the key is a stand-in too."
	| storedKey valueDeferred storedValue |
	(self defersStandIn: aKey) ifFalse: [ ^ super copyOfKey: aKey value: aValue into: aDictionary ].
	storedKey := self placeholderOf: aKey.
	valueDeferred := self defersCopyOf: aValue.
	storedValue := valueDeferred ifTrue: [ aValue ] ifFalse: [ aValue deepCopyIn: self ].
	self defer: aKey as: #key extra: storedValue in: aDictionary.
	valueDeferred ifTrue: [ self defer: aValue as: #value extra: storedKey in: aDictionary ].
	aDictionary at: storedKey put: storedValue
]

{ #category : #hooks }
RemoteDeepCopies >> afterWalk [
	"The stand-ins' copies put in place (replaceStandIns), then what an extension of DeepCopies does
	with the records that are its own. What it walks with me may defer stand-ins again: then both once
	more, with the records that are new, until no stand-in is left."
	| var seen |
	seen := nil.
	[ self replaceStandIns.
	seen := self deferred isNil ifFalse: [ self deferred copy ].
	super afterWalk.
	self deferred notNil and: [ self deferred anySatisfy: [ :record | self isStandIn: (record at: 3) ] ] ] whileTrue: [
		seen isNil ifFalse: [
			deferred := self deferred reject: [ :record | seen anySatisfy: [ :each | each == record ] ] ] ]
]

{ #category : #private }
RemoteDeepCopies >> replaceStandIns [
	"Each deferred stand-in's copy, asked of its route once, put in every place the walk kept the
	stand-in or its placeholder, in the order the walk met them. A copy the route answers inside a
	TESSERA turn is walked with me too (the staged copy's deepCopyIn:), and what that walk defers is
	put in place after. What else was deferred stays in deferred, in its order, each record naming
	what is stored now: the copy, where a stand-in was the key or the value beside its referent."
	| var others |
	others := nil.
	[ self deferred notNil ] whileTrue: [
		| records |
		records := self deferred.
		deferred := nil.
		records do: [ :record |
			(self isStandIn: (record at: 3))
				ifTrue: [ self replace: record ]
				ifFalse: [
					others isNil ifTrue: [ others := OrderedCollection new ].
					others add: record ] ] ].
	others isNil ifTrue: [ ^ self ].
	others do: [ :record |
		(record at: 2) == #value ifTrue: [ record at: 4 put: (self keyStoredFor: (record at: 4)) ].
		((record at: 2) == #key and: [ self isStandIn: (record at: 4) ]) ifTrue: [ record at: 4 put: ((record at: 4) deepCopyIn: self) ] ].
	deferred := others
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
	"Put the copy of aRecord's stand-in where aRecord says the walk kept it or its placeholder: a
	slot by its number, a member by its count, a key with the value stored under it now, a value
	under the key it is stored under now (the key's copy, when the key was a stand-in too)."
	| copy role standIn extra replacement |
	copy := aRecord at: 1.
	role := aRecord at: 2.
	standIn := aRecord at: 3.
	extra := aRecord at: 4.
	replacement := standIn deepCopyIn: self.
	role == #slot ifTrue: [ ^ self store: replacement inSlot: extra of: copy ].
	role == #member ifTrue: [ | placeholder |
		placeholder := self placeholderOf: standIn.
		extra timesRepeat: [ copy remove: placeholder ].
		extra = 1
			ifTrue: [ copy add: replacement ]
			ifFalse: [ copy add: replacement withOccurrences: extra ].
		^ self ].
	role == #key ifTrue: [ | placeholder value |
		placeholder := self placeholderOf: standIn.
		value := copy at: placeholder.
		copy removeKey: placeholder.
		copy at: replacement put: value.
		^ self ].
	role == #value ifTrue: [
		copy at: (self keyStoredFor: extra) put: replacement.
		^ self ].
	self error: 'a deferred record of an unknown role'
]

{ #category : #private }
RemoteDeepCopies >> keyStoredFor: aKey [
	"The key an entry recorded under aKey is stored under once the keys are in place: the copy of
	the stand-in aKey stands for when aKey is a placeholder, else aKey."
	^ (Behavior classOf: aKey) == RemoteCopyPlaceholder
		ifTrue: [ aKey standIn deepCopyIn: self ]
		ifFalse: [ aKey ]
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
