"I am a process-local storage cell: each logical process sees its own value. As every
process-local facility must (spec §6.4), I declare one initialization rule, chosen at creation:

	ProcessLocal default: anObject      every process starts with anObject (default state)
	ProcessLocal copying: anObject      a child starts with the creator's current value at
	                                    creation (copied creation-time value)
	ProcessLocal fresh: aBlock          a process gets aBlock value at its first read (fresh
	                                    child-specific value)

Worker-local state is never a source of initialization. Inside a transaction a value: store is
tentative and obeys rollback (§17.3).

aBlock is an initialization rule. Each process evaluates it for itself, at its first read, and until
then has no value: isBound answers false. A store before that read gives the value and spares the
evaluation; nil is a value like any other. The rule is ordinary code of the reading process: outside
a transaction it may perform every effect, inside one it is part of the attempt (TransactionEffectError
where the transaction refuses the operation), and an abort or a retry takes the value back, so that
the next read evaluates the rule again. So does a rule that an exception left. A rule that needs an
effect is read, or its value stored, before the transaction begins.

A rule may store into its own binding: value: gives the value, and what the rule answers is
dropped. A read of the binding by its own rule before such a store — directly, or through another
binding's rule — has no value to answer and signals RecursiveInitialization at that read (§4.9.4). A
process that the rule creates has a binding of its own.

A variable whose identity is its meaning — each process's value is kept for me, not for an equal
object —, I am my own deep copy (deepCopyInto:, deepCopiesBySnapshot; D180), as DynamicBinding is:
a copy would be another cell, holding no process's value of mine. So are the cells region 0 holds
for every class-side local variable (Exception's Tags, Random's Default)."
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
	"The current process's value: the stored one, else what the rule gives (§6.4)."
	self isBound ifTrue: [ ^ self privateValue ].
	rule == #fresh ifFalse: [ ^ initializer ].
	^ self initializeTo: (self valueOfRule: initializer)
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
ProcessLocal >> initializeTo: anObject [
	"anObject is what the rule answered: store it and answer it, unless the rule has stored the
	binding itself; then answer that value."
	^ self isBound ifTrue: [ self privateValue ] ifFalse: [ self value: anObject ]
]

{ #category : #private }
ProcessLocal >> valueOfRule: aBlock [
	"The value of aBlock, my rule, evaluated here and in progress until it answers or is left. The
	primitive fails when an evaluation of my rule is in progress in this process: this read is a
	nested one."
	<primitive: #processLocalRuleValue>
	^ RecursiveInitialization signal: 'the initialization rule of a process-local binding read the binding while it was uninitialized'
]

{ #category : #private }
ProcessLocal >> privateValue [
	<primitive: #processLocalValue>
	^ self error: 'process-local value is not set'
]

{ #category : #copying }
ProcessLocal >> deepCopyInto: copies [
	"A variable whose identity is its meaning: my own deep copy (D180), as DynamicBinding is."
	^ self
]

{ #category : #copying }
ProcessLocal >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
