"I am the stable, application-visible identity of a logical process (spec §5.2): a managed
schedulable continuation with its own logical stack, dynamic bindings, handler state,
process-local storage, cancellation state, pool association, priority and access authority,
independent of the physical worker executing it (§5.3).

A reference to me is non-authorizing (§8.11.7): it supports identity, printing and the name
label, but inspection of lifecycle state (priority, isTerminated) is permitted only to the
process itself, by intrinsic authority of the current execution, or to a holder of a separately
declared inspection capability; other callers get OwnershipError before any state is read
(§8.11.8). Stage 1 provides no suspend, resume or terminate protocol. My storage is
runtime-protected, so the accessors are primitives."
Class {
	#name : #Process,
	#superclass : #IdentityObject,
	#category : 'Kernel-Processes'
}

{ #category : #'instance creation' }
Process class >> new [
	"Processes are created by the scheduler and the concurrency facilities (stage 2), never
	directly."
	^ self shouldNotImplement
]

{ #category : #accessing }
Process >> name [
	"The label that the process gave itself (name:), or the name of the actor whose turn it runs; nil without one.
	Identity-only observation, open to every holder."
	<primitive: #processName>
	self primitiveFailed
]

{ #category : #accessing }
Process >> name: aString [
	"Relabel the receiver; permitted to the receiver itself only. aString is a completed String, of which I keep a
	copy: InvalidArgument for anything else, ResourceExhausted where the heap refuses the copy."
	<primitive: #processSetName>
	self isActiveProcess ifTrue: [ ^ InvalidArgument signal: 'the name of a process is a completed String' ].
	^ OwnershipError signal: 'only a process may rename itself'
]

{ #category : #accessing }
Process >> priority [
	"The base priority (§6.6), an Integer band — 0 low, 1 normal, 2 high — as the scheduler holds
	it now: inherited from the creator, changed by the principal of a Task through priority:
	(§8.11.6). Requires intrinsic or declared authority."
	<primitive: #processPriority>
	^ OwnershipError signal: 'a process reference does not grant lifecycle inspection'
]

{ #category : #testing }
Process >> isTerminated [
	"Whether the receiver has established its terminal outcome (§8.5); requires intrinsic or
	declared authority."
	<primitive: #processIsTerminated>
	^ OwnershipError signal: 'a process reference does not grant lifecycle inspection'
]

{ #category : #testing }
Process >> isActiveProcess [
	^ self == Processor activeProcess
]

{ #category : #printing }
Process >> printOn: aStream [
	"With my name, where I have one: most processes never gave themselves any."
	aStream nextPutAll: 'a Process'.
	self name ifNotNil: [ :name | aStream nextPut: $(; nextPutAll: name; nextPut: $) ]
]

{ #category : #copying }
Process >> deepCopyInto: copies [
	"A process is a protocol object: its own deep copy (D174 (3))."
	^ self
]

{ #category : #copying }
Process >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
