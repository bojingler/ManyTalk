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
nesting, §18.1), and so it does while allocateDuring: selects a region. The copies, and I, are
allocated where the caller allocates (§4.12.2): the attempt's allocations outlive its commit there.
So under a shared region's allocateDuring: a graph holding the caller's own objects cannot be
copied: I, and a shallow copy until its slots are replaced, would hold them (BoundaryViolation,
§4.14.5), as a copy of such an object fails there.

The walk reaches a referent only by sending it deepCopyIn: — which decides, for the referent's own
class, whether it is copied (IdentityObject >> deepCopyIn:) — and writes nothing but its copies and
me. Its parts are methods a class extension can redefine: walk:, the body that runs inside the
transaction; afterWalk, run with me when the walk is complete — when the copy's own atomic: block
has returned, inside the caller's transaction too, or after a walk outside one —, and empty in the
kernel; and defersCopyOf:, asked by copyOf:inSlot:of: for every object a copy's slot holds, false in
the kernel. An extension that answers true for a referent keeps it as itself in that slot during the
walk and finds the slot in deferred, so that its afterWalk can copy the referent after the
transaction and store the copy there."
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
	inside the caller's transaction. While allocateDuring: selects a region (AllocationDomain
	current) the walk runs inside one transaction from the start: its map is allocated there too,
	and a shared region's object may not hold the block that abandons a walk outside
	(BoundaryViolation). afterWalk runs once, with the map of the walk that answers, when that walk
	is complete."
	| inside |
	(Transaction isActive or: [ AllocationDomain current notNil ]) ifFalse: [
		| outside |
		outside := self new.
		(outside walkOutside: anObject) ifTrue: [
			outside afterWalk.
			^ outside result ] ].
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
		^ self error: 'a deep copy reads an object another execution may write only inside a transaction: begin it with deepCopy' ]
]

{ #category : #walking }
DeepCopies >> copyOf: anObject inSlot: index of: aCopy [
	"The object to store in slot index of aCopy, a copy the walk made, for anObject, the object the
	original held there: anObject's deep copy (deepCopyIn:), or anObject itself when defersCopyOf:
	answers true, recorded in deferred with aCopy and index. The slots of an object are numbered
	from 1 over its named slots, then on over its indexed ones (IdentityObject >>
	deepCopySlotsIn:)."
	(self defersCopyOf: anObject) ifFalse: [ ^ anObject deepCopyIn: self ].
	deferred isNil ifTrue: [ deferred := OrderedCollection new ].
	deferred add: (Array with: aCopy with: index with: anObject).
	^ anObject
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
	"The slots whose objects the walk kept as themselves (copyOf:inSlot:of:), in the order met, each
	an Array of the copy, the slot's number and the object; nil when there are none."
	^ deferred
]
