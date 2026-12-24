"I am a dynamically scoped variable (spec §5.2 dynamic bindings, §6.3): value answers the
binding established by the innermost active value:during: of the current logical process, or my
default when none is active. value:during: establishes the binding immediately before the body
runs and restores the previous one on every exit (normal return, exception, non-local return,
cancellation) through ensure:. Rebinding in one process never rebinds another.

Inheritable bindings (§6.2, §10.4, §11.3; ADR-018 E.9). A child process starts from a snapshot
of its creator's bindings, taken at its creation, and a binding is inheritable when its value
may cross to the child: it passes the child's boundary rule (§7) — a value, a read-only literal,
a shared or protocol object (a SharedReference, a SafeCallable, a class, a Symbol), or, for a
structured child, storage its accepted plan lends it. Any other binding — a process-owned Array,
an ordinary block, an owner-bound handle — is not inherited: the child sees my default for it,
never the creator's object, and its creation still succeeds. Independent children (a future, a
Task) snapshot the creator's bindings when they are created; structured children start from one
snapshot their operation took once — TaskScope run: when the scope is created, a parallel
collection or reduction at its admission — so every fork and every callback of one operation
sees the same bindings whatever runs meanwhile, and rebinding in the owner afterwards reaches
none of them. A callback's bindings come from that common snapshot, never from the callback that
ran before it on the same worker (§11.3). The child's own value:during: rebinds only the child.
Whether the creation that would carry an inadmissible binding should be rejected instead is the
owner's open question 3 of ADR-018; the default above applies.

A variable whose identity is its meaning — value:during: binds me, not an equal object —, I am my
own deep copy (deepCopyInto:, deepCopiesBySnapshot; D180), as the protocol objects are: a copy
would be another variable that no binding of mine reaches. So are the bindings region 0 holds
(ChangeJournal's, ScheduleScript's)."
Class {
	#name : #DynamicBinding,
	#superclass : #IdentityObject,
	#instVars : [ 'default' ],
	#category : 'Kernel-Processes'
}

{ #category : #'instance creation' }
DynamicBinding class >> default: anObject [
	^ self new setDefault: anObject
]

{ #category : #initialization }
DynamicBinding >> setDefault: anObject [
	default := anObject
]

{ #category : #accessing }
DynamicBinding >> default [
	^ default
]

{ #category : #accessing }
DynamicBinding >> value [
	"The current process's binding for the receiver, or default."
	^ self isBound ifTrue: [ self privateValue ] ifFalse: [ default ]
]

{ #category : #accessing }
DynamicBinding >> value: anObject during: aBlock [
	"Evaluate aBlock with the receiver bound to anObject in the current process; restore the
	previous binding on every exit. The binding is part of what ensure: protects, so that nothing
	comes between the two: neither an aBlock that is no block nor a cancellation leaves it. aBlock
	is sent ensure: and not value, which an Association, a future and others answer too: what is no
	block is refused."
	| wasBound previous |
	wasBound := self isBound.
	previous := wasBound ifTrue: [ self privateValue ] ifFalse: [ nil ].
	^ [ self privateBind: anObject. aBlock ensure: [ ] ]
		ensure: [ wasBound ifTrue: [ self privateBind: previous ] ifFalse: [ self privateUnbind ] ]
]

{ #category : #testing }
DynamicBinding >> isBound [
	"Whether the current process has an active binding for the receiver."
	<primitive: #dynamicBindingIsBound>
	self primitiveFailed
]

{ #category : #private }
DynamicBinding >> privateValue [
	"The current process's binding; fails when unbound."
	<primitive: #dynamicBindingValue>
	^ self error: 'dynamic variable is not bound'
]

{ #category : #private }
DynamicBinding >> privateBind: anObject [
	<primitive: #dynamicBindingBind>
	self primitiveFailed
]

{ #category : #private }
DynamicBinding >> privateUnbind [
	<primitive: #dynamicBindingUnbind>
	self primitiveFailed
]

{ #category : #copying }
DynamicBinding >> deepCopyInto: copies [
	"A variable whose identity is its meaning: my own deep copy (D180), as the protocol objects
	are."
	^ self
]

{ #category : #copying }
DynamicBinding >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
