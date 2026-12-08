"I am the map of copies of a deep copy that a deepCopyInto: of a class's own makes over a shared
receiver's snapshot (IdentityObject >> deepCopyOfSnapshot; slice WS-K72, the administrator's
decision D178): the receiver is another execution's to write, so the method runs over its
snapshot, taken in one transaction, and recording the snapshot's copy records it for the receiver
too — a reference back to the receiver, which the snapshot and the objects its postCopy made may
hold, then finds the receiver's deep copy rather than the shared receiver itself. An
IdentityDictionary otherwise, made for one such deep copy and dropped with it; the kernel's own
copying classes deep-copy a snapshot in place and use none."
Class {
	#name : #SnapshotCopies,
	#superclass : #IdentityDictionary,
	#instVars : [ 'receiver', 'snapshot' ],
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
SnapshotCopies class >> of: aReceiver snapshot: aSnapshot [
	"An empty map for the deep copy of aReceiver, made over aSnapshot, aReceiver's atomicCopy."
	^ self new setReceiver: aReceiver snapshot: aSnapshot
]

{ #category : #initialization }
SnapshotCopies >> setReceiver: aReceiver snapshot: aSnapshot [
	receiver := aReceiver.
	snapshot := aSnapshot
]

{ #category : #accessing }
SnapshotCopies >> at: key put: value [
	"Record value as key's copy, and as the receiver's too when key is the snapshot."
	key == snapshot ifTrue: [ super at: receiver put: value ].
	^ super at: key put: value
]
