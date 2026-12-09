"Fixture of DeepCopyTest (slice WS-K75): a Set whose subclass adds a named slot, a note, so that a
deep copy, which rebuilds the Set from its members' copies (HashedCollection >> deepCopyInto:),
copies the note as a slot too rather than leave it aliased to the original's
(IdentityObject >> deepCopyNamedSlotsAfter:in:)."
Class {
	#name : #DeepCopyNotedSet,
	#superclass : #Set,
	#instVars : [ 'note' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
DeepCopyNotedSet >> note [
	^ note
]

{ #category : #accessing }
DeepCopyNotedSet >> note: anObject [
	note := anObject
]
