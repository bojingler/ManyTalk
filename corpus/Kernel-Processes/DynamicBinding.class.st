"I am a dynamically scoped variable (spec §5.2 dynamic bindings, §6.3): value answers the
binding established by the innermost active value:during: of the current logical process, or my
default when none is active. value:during: establishes the binding immediately before the body
runs and restores the previous one on every exit (normal return, exception, non-local return,
cancellation) through ensure:. A child process starts from a snapshot of the inheritable
bindings at its creation (§6.2); rebinding in one process never rebinds another."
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
	previous binding on every exit."
	| wasBound previous |
	wasBound := self isBound.
	previous := wasBound ifTrue: [ self privateValue ] ifFalse: [ nil ].
	self privateBind: anObject.
	^ aBlock ensure: [ wasBound ifTrue: [ self privateBind: previous ] ifFalse: [ self privateUnbind ] ]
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
