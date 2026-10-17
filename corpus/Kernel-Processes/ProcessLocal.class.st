"I am a process-local storage cell: each logical process sees its own value. As every
process-local facility must (spec §6.4), I declare one initialization rule, chosen at creation:

	ProcessLocal default: anObject      every process starts with anObject (default state)
	ProcessLocal copying: anObject      a child starts with the creator's current value at
	                                    creation (copied creation-time value)
	ProcessLocal fresh: aBlock          a process gets aBlock value on first access (fresh
	                                    child-specific value); aBlock is an application
	                                    callback and runs in the accessing process, outside
	                                    any partially established runtime state

Worker-local state is never a source of initialization. Inside a transaction a value: store is
tentative and obeys rollback (§17.3)."
Class {
	#name : #ProcessLocal,
	#superclass : #IdentityObject,
	#instVars : [ 'rule', 'initializer' ],
	#category : 'Kernel-Processes'
}

{ #category : #'instance creation' }
ProcessLocal class >> default: anObject [
	^ self new setRule: #default initializer: anObject
]

{ #category : #'instance creation' }
ProcessLocal class >> copying: anObject [
	^ self new setRule: #copied initializer: anObject
]

{ #category : #'instance creation' }
ProcessLocal class >> fresh: aBlock [
	^ self new setRule: #fresh initializer: aBlock
]

{ #category : #initialization }
ProcessLocal >> setRule: aSymbol initializer: anObject [
	rule := aSymbol.
	initializer := anObject
]

{ #category : #accessing }
ProcessLocal >> rule [
	"#default, #copied or #fresh"
	^ rule
]

{ #category : #accessing }
ProcessLocal >> value [
	self isBound ifTrue: [ ^ self privateValue ].
	rule == #fresh ifTrue: [ ^ self value: initializer value ].
	^ initializer
]

{ #category : #accessing }
ProcessLocal >> value: anObject [
	"Set the current process's value."
	<primitive: #processLocalSet>
	self primitiveFailed
]

{ #category : #testing }
ProcessLocal >> isBound [
	"Whether the current process has stored (or inherited by copying) a value."
	<primitive: #processLocalIsBound>
	self primitiveFailed
]

{ #category : #private }
ProcessLocal >> privateValue [
	<primitive: #processLocalValue>
	^ self error: 'process-local value is not set'
]
