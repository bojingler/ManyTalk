"I am the map of copies of one deep copy and its walk (Object >> deepCopy; slice WS-K75, the
administrator's decision D180): each identity object the walk has met, mapped to its copy or to
itself. I am an IdentityDictionary in every other respect — any key, any value, at:put: as a
Dictionary's —, made for one deep copy and dropped with it.

The walk (deepCopyOf:). A deep copy is one moment's state. While every object it reads is one no
other execution writes — the caller's own, fresh or borrowed, or what a read-only lease admits —
it runs outside any transaction (walkOutside:). An object another execution may write, region 0's
or a shared region's (basicIsShared), is read only inside one transaction: when the walk is about
to read such an object (ensureTransaction), the walk outside is abandoned — its copies are garbage,
nothing else was written — and the whole deep copy is walked again from the receiver inside one
Transaction atomic:, with a new map for each attempt, so that every read of the graph belongs to
that transaction. Inside the caller's transaction the walk runs in it from the start (flattened
nesting, §18.1), and so it does while allocateDuring: selects a shared region, where I am
allocated too and may not hold the block that abandons a walk outside. The copies, and I, are
allocated where the caller allocates (§4.12.2): the attempt's allocations outlive its commit there.

A limit: aSharedRegion allocateDuring: [ anOwnedGraph deepCopy ] raises BoundaryViolation. A graph
holding the caller's own objects cannot be copied into a shared region: I, and a shallow copy until
its slots are replaced, would hold them (§4.14.5), as a copy of such an object fails there.

The walk reaches a referent only by sending it deepCopyIn: — which decides, for the referent's own
class, whether it is copied (IdentityObject >> deepCopyIn:) — and writes nothing but its copies and
me. Its parts are methods a class extension can redefine: walk:, the body that runs inside the
transaction; afterWalk, run with me when the walk is complete — when the copy's own atomic: block
has returned, inside the caller's transaction too, or after a walk outside one —, and empty in the
kernel; and defersCopyOf:, false in the kernel, asked for every referent a copy holds: by
copyOf:inSlot:of: for a named slot and copyOf:inElement:of: for an indexed one, by copyOfMember:of: and copyOfMember:occurrences:of: for a member of a
rebuilt Set, IdentitySet, WeakIdentitySet or Bag, by copyOfKey:value:into: for an entry of a
rebuilt Dictionary, IdentityDictionary or WeakIdentityKeyDictionary. An extension that answers true
for a referent keeps it as itself in that place during the walk — a deferred key or member is then
hashed by the rebuilt collection as itself — and finds the place in deferred, so that its afterWalk
can copy the referent after the transaction and put the copy there. Each record of deferred is an
Array { copy. role. referent. extra }, copy the walk's copy that holds the referent:
- #slot: extra the number of the indexed slot, counted from 1, or nil for an instance variable. Its
  place is where copy holds referent: before afterWalk a change of the class (§28.3) may give the
  variable another number and another name (store:for:inSlot:of: puts an object there);
- #member: extra the number of occurrences, a Bag's count, else 1;
- #key: extra the value stored under the key, as stored (itself when that value is deferred too);
- #value: extra the key it is stored under, as stored (itself when that key is deferred too).
No record holds a block: under allocateDuring: of a shared region I, and my records, are the
region's."
Class {
	#name : #DeepCopies,
	#superclass : #IdentityDictionary,
	#instVars : [ 'escape', 'result', 'deferred' ],
	#category : 'Kernel-Collections'
}

{ #category : #copying }
DeepCopies class >> deepCopyOf: anObject [
	"anObject's deep copy, one moment's state (D180): walked outside any transaction while it reads
	only what no other execution writes, else walked again inside one Transaction atomic:; in place
	inside the caller's transaction. While allocateDuring: selects a shared region the walk runs
	inside one transaction from the start: the map, allocated there too (basicIsShared), may not
	hold the block that abandons a walk outside (BoundaryViolation). afterWalk runs once, with the
	map of the walk that answers, when that walk is complete."
	| inside |
	Transaction isActive ifFalse: [
		| outside |
		outside := self new.
		outside basicIsShared ifFalse: [
			(outside walkOutside: anObject) ifTrue: [
				outside afterWalk.
				^ outside result ] ] ].
	inside := Transaction atomic: [ self new walk: anObject; yourself ].
	inside afterWalk.
	^ inside result
]

{ #category : #walking }
DeepCopies >> walkOutside: anObject [
	"Walk anObject outside any transaction; answer true when the walk is complete, false when it
	was abandoned at an object another execution may write (ensureTransaction's non-local return)."
	escape := [ ^ false ].
	self walk: anObject.
	escape := nil.
	^ true
]

{ #category : #walking }
DeepCopies >> walk: anObject [
	"The walk: anObject's deep copy, recorded as the result. Inside Transaction atomic: this is the
	transaction's body."
	result := anObject deepCopyIn: self
]

{ #category : #walking }
DeepCopies >> ensureTransaction [
	"The walk is about to read an object another execution may write (IdentityObject >>
	deepCopyIn:): outside a transaction the walk deepCopyOf: began there is abandoned, to be walked
	again inside one; inside one, nothing. A walk begun outside one by other means — deepCopyIn: or
	walk: sent to a new map — is refused here, rather than read the object outside a transaction."
	escape ifNotNil: [ ^ escape value ].
	Transaction isActive ifFalse: [
		^ self error:
			'a deep copy reads a shared object only inside a transaction: begin it with deepCopy' ]
]

{ #category : #walking }
DeepCopies >> copyOf: anObject inSlot: index of: aCopy [
	"The object to store in slot index of aCopy, a copy the walk made, for anObject, the object the
	original held there: anObject's deep copy (deepCopyIn:), or anObject itself when defersCopyOf:
	answers true, recorded in deferred as { aCopy. #slot. anObject. nil }. The named
	slots are numbered from 1 (instVarAt:); a number beyond them names an indexed slot, as
	copyOf:inElement:of: does by its own number. For a class whose variables stay what they are, as a
	remote object's do; another one goes over them in one step (IdentityObject >>
	deepCopyNamedSlotsAfter:in:)."
	| named |
	named := (Behavior allInstanceVariableNamesOf: (Behavior classOf: aCopy)) size.
	^ index <= named
		ifTrue: [ self copyOf: anObject inVariableOf: aCopy ]
		ifFalse: [ self copyOf: anObject inElement: index - named of: aCopy ]
]

{ #category : #walking }
DeepCopies >> copyOf: anObject inVariableOf: aCopy [
	"As copyOf:inSlot:of:, for an instance variable of aCopy that holds anObject."
	^ self copyOf: anObject as: #slot extra: nil in: aCopy
]

{ #category : #walking }
DeepCopies >> copyOf: anObject inElement: index of: aCopy [
	"As copyOf:inSlot:of:, for the indexed slot index of aCopy (basicAt:), recorded as { aCopy. #slot.
	anObject. index }."
	^ self copyOf: anObject as: #slot extra: index in: aCopy
]

{ #category : #walking }
DeepCopies >> store: anObject for: aReferent inSlot: aNumberOrNil of: aCopy [
	"Store anObject in the place of aCopy that a #slot record of aReferent with the extra aNumberOrNil
	names: the indexed slot of that number, or the instance variable that holds aReferent."
	aNumberOrNil isNil
		ifTrue: [ aCopy basicReplaceNamedSlots: { aReferent } by: { anObject } from: 1 to: 1 after: nil ]
		ifFalse: [ aCopy basicAt: aNumberOrNil put: anObject ]
]

{ #category : #walking }
DeepCopies >> copyOfMember: anObject of: aCopy [
	"The object to add to aCopy, a Set, IdentitySet or WeakIdentitySet the walk is rebuilding, for
	anObject, a member of the original: its deep copy, or anObject itself when defersCopyOf:
	answers true, recorded as { aCopy. #member. anObject. 1 }."
	^ self copyOfMember: anObject occurrences: 1 of: aCopy
]

{ #category : #walking }
DeepCopies >> copyOfMember: anObject occurrences: anInteger of: aCopy [
	"The object to add anInteger times to aCopy, a collection the walk is rebuilding (a Bag), for
	anObject, a member of the original occurring anInteger times: its deep copy, or anObject itself
	when defersCopyOf: answers true, recorded as { aCopy. #member. anObject. anInteger }."
	^ self copyOf: anObject as: #member extra: anInteger in: aCopy
]

{ #category : #walking }
DeepCopies >> copyOfKey: aKey value: aValue into: aDictionary [
	"Store in aDictionary, a dictionary the walk is rebuilding, the copy of the original's entry
	aKey -> aValue: each of the two by its deep copy, or as itself when defersCopyOf: answers true,
	recorded as { aDictionary. #key. aKey. the value stored } or { aDictionary. #value. aValue. the
	key stored }. The key is asked and copied first, then the value, as the entry was read."
	| keyDeferred storedKey valueDeferred storedValue |
	keyDeferred := self defersCopyOf: aKey.
	storedKey := keyDeferred ifTrue: [ aKey ] ifFalse: [ aKey deepCopyIn: self ].
	valueDeferred := self defersCopyOf: aValue.
	storedValue := valueDeferred ifTrue: [ aValue ] ifFalse: [ aValue deepCopyIn: self ].
	keyDeferred ifTrue: [ self defer: aKey as: #key extra: storedValue in: aDictionary ].
	valueDeferred ifTrue: [ self defer: aValue as: #value extra: storedKey in: aDictionary ].
	aDictionary at: storedKey put: storedValue
]

{ #category : #private }
DeepCopies >> copyOf: anObject as: aRole extra: anExtra in: aCopy [
	"anObject's deep copy, or anObject itself, recorded with aRole and anExtra, when defersCopyOf:
	answers true."
	(self defersCopyOf: anObject) ifFalse: [ ^ anObject deepCopyIn: self ].
	self defer: anObject as: aRole extra: anExtra in: aCopy.
	^ anObject
]

{ #category : #private }
DeepCopies >> defer: anObject as: aRole extra: anExtra in: aCopy [
	"Record that aCopy holds anObject as itself, in the place aRole and anExtra name."
	deferred isNil ifTrue: [ deferred := OrderedCollection new ].
	deferred add: (Array with: aCopy with: aRole with: anObject with: anExtra)
]

{ #category : #hooks }
DeepCopies >> defersCopyOf: anObject [
	"Whether the walk keeps anObject as itself in the slot of a copy that holds it, the slot
	recorded in deferred for afterWalk: false. A class extension may answer otherwise; anObject is
	an argument, sent no message here."
	^ false
]

{ #category : #hooks }
DeepCopies >> afterWalk [
	"Run once the walk is complete, with this map: after the copy's own atomic: block has returned —
	inside the caller's transaction too — or after a walk outside any transaction. Nothing here; a
	class extension that defers referents (defersCopyOf:) copies them here."
]

{ #category : #accessing }
DeepCopies >> result [
	"The deep copy of the object the walk began with."
	^ result
]

{ #category : #accessing }
DeepCopies >> deferred [
	"The places whose objects the walk kept as themselves (defersCopyOf:), in the order met, each an
	Array { copy. role. referent. extra } (my class comment); nil when there are none."
	^ deferred
]
