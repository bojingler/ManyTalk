"Fixture of DeepCopyTest (slice WS-K75): a DeepCopies extended as a branch extends it — TESSERA's,
whose stand-ins may not be copied inside the walk's transaction. It defers every WeakElementFixture
the walk meets (defersCopyOf:), which then stays as itself in its place, and in afterWalk copies
each deferred referent (deepCopyIn:, so that one referent deferred in several places gets one copy)
and puts the copy in the place its record names: a slot by its number, a member by its count, a key
with the value stored under it, a value under the key it is stored under (DeepCopies' class
comment) — an extra that is itself a deferred referent, the other half of an entry whose key and
value are both deferred, mapped to its copy too. The deep copy it answers must equal the one
DeepCopies makes."
Class {
	#name : #DeepCopyDeferringFixture,
	#superclass : #DeepCopies,
	#category : 'Kernel-Tests'
}

{ #category : #hooks }
DeepCopyDeferringFixture >> defersCopyOf: anObject [
	"Every WeakElementFixture, by its class (no message to it)."
	^ (Behavior classOf: anObject) == WeakElementFixture
]

{ #category : #hooks }
DeepCopyDeferringFixture >> afterWalk [
	"Each deferred referent's copy put in its place, in the order the walk met them."
	self deferred isNil ifTrue: [ ^ self ].
	self deferred do: [ :record | self replace: record ]
]

{ #category : #private }
DeepCopyDeferringFixture >> replacementOf: anObject [
	"anObject's copy when the walk deferred it (a referent of a record), else anObject itself."
	^ (self deferred anySatisfy: [ :record | (record at: 3) == anObject ])
		ifTrue: [ anObject deepCopyIn: self ]
		ifFalse: [ anObject ]
]

{ #category : #private }
DeepCopyDeferringFixture >> replace: aRecord [
	"Put the copy of aRecord's referent where aRecord says the walk kept the referent itself."
	| copy role referent extra replacement |
	copy := aRecord at: 1.
	role := aRecord at: 2.
	referent := aRecord at: 3.
	extra := aRecord at: 4.
	replacement := referent deepCopyIn: self.
	role == #slot ifTrue: [ ^ self store: replacement inSlot: extra of: copy ].
	role == #member ifTrue: [
		extra timesRepeat: [ copy remove: referent ].
		extra timesRepeat: [ copy add: replacement ].
		^ self ].
	role == #key ifTrue: [
		copy removeKey: referent.
		copy at: replacement put: (self replacementOf: extra).
		^ self ].
	role == #value ifTrue: [
		copy at: (self replacementOf: extra) put: replacement.
		^ self ].
	self error: 'a deferred record of an unknown role'
]

{ #category : #private }
DeepCopyDeferringFixture >> store: anObject inSlot: index of: aCopy [
	"Slots numbered from 1 over the named ones, then on over the indexed ones."
	| named |
	named := (Behavior classOf: aCopy) instSize.
	index <= named
		ifTrue: [ aCopy instVarAt: index put: anObject ]
		ifFalse: [ aCopy basicAt: index - named put: anObject ]
]
