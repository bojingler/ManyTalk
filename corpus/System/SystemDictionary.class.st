"I am the class of the global Smalltalk, the dictionary of global bindings (classes and the
well-known globals Processor, Transcript, Smalltalk). Bindings are runtime metadata (spec §4.9)
shared by every process; at:put: is the synchronised binding-modification protocol of §1.10 and
§28.3: it rebinds a name without altering the objects bound before, is a code-modification
boundary, and is forbidden inside a transaction. Reads are ordinary shared managed-memory reads."
Class {
	#name : #SystemDictionary,
	#superclass : #IdentityObject,
	#category : 'System'
}

{ #category : #accessing }
SystemDictionary >> at: aSymbol [
	^ self at: aSymbol ifAbsent: [ KeyNotFound signalFor: aSymbol ]
]

{ #category : #accessing }
SystemDictionary >> at: aSymbol ifAbsent: aBlock [
	^ (self includesKey: aSymbol) ifTrue: [ self primAt: aSymbol ] ifFalse: [ aBlock value ]
]

{ #category : #accessing }
SystemDictionary >> at: aSymbol put: anObject [
	"Bind aSymbol to anObject, creating the binding when needed (§1.10). Fails with
	TransactionEffectError inside a transaction."
	<primitive: #globalAtPut>
	^ self error: 'cannot bind ', aSymbol printString
]

{ #category : #accessing }
SystemDictionary >> includesKey: aSymbol [
	<primitive: #globalIncludesKey>
	self primitiveFailed
]

{ #category : #accessing }
SystemDictionary >> keys [
	"The bound names, as an Array of Symbols."
	<primitive: #globalKeys>
	self primitiveFailed
]

{ #category : #accessing }
SystemDictionary >> classNamed: aSymbol [
	"The class bound to aSymbol; failing that, a class of that name declared at run time
	(ValueClass named:..., which no global names); nil when there is none."
	| value |
	value := self at: aSymbol ifAbsent: [ nil ].
	(value notNil and: [ value isClass ]) ifTrue: [ ^ value ].
	^ Object allSubclasses detect: [ :each | each name == aSymbol ] ifNone: [ nil ]
]

{ #category : #'accessing classes' }
SystemDictionary >> allClasses [
	"Every class of the image (not the metaclasses), as an Array sorted by name: Object and
	all its subclasses, including classes declared at run time, which are reachable through
	their superclass's subclasses although no global names them. A read of protected
	metadata; the result is a fresh owned Array."
	^ Object withAllSubclasses sorted: [ :a :b | a name <= b name ]
]

{ #category : #'accessing classes' }
SystemDictionary >> allClassesDo: aBlock [
	"Evaluate aBlock with every class of the image, in name order."
	self allClasses do: aBlock
]

{ #category : #private }
SystemDictionary >> primAt: aSymbol [
	<primitive: #globalAt>
	^ KeyNotFound signalFor: aSymbol
]

{ #category : #printing }
SystemDictionary >> printOn: aStream [
	aStream nextPutAll: 'Smalltalk'
]

{ #category : #bootstrap }
SystemDictionary >> bootstrap [
	"The in-image boot phase (ADR-009). The image builder runs this once after lowering, in the
	privileged boot process whose allocation domain is the image-shared region, and saves the
	image afterwards. Everything allocated here is shared storage that every later process may
	read: the instances declared by #globals get their initialize, classes get their class-side
	initialize, and the result is checked before the image is written. Keep this small: it runs
	with privileged allocation authority."
	self bootstrapGlobals.
	self bootstrapClasses.
	self bootstrapCheck
]

{ #category : #bootstrap }
SystemDictionary >> bootstrapGlobals [
	"Initialise the instances the image builder created for the #globals declarations of the
	package manifests. The builder cannot run Smalltalk, so their state is created here, in
	shared storage."
	#(#Processor #Transcript) do: [ :name |
		| global |
		global := self at: name ifAbsent: [ nil ].
		global isNil ifFalse: [ global initialize ] ]
]

{ #category : #bootstrap }
SystemDictionary >> bootstrapClasses [
	"Run the class-side initialize of every class that defines one, superclasses first: the
	place for class-side constants and caches, which thereby live in shared storage."
	(Object class includesSelector: #initialize) ifTrue: [ Object initialize ].
	Object allSubclasses do: [ :class |
		(class class includesSelector: #initialize) ifTrue: [ class initialize ] ]
]

{ #category : #bootstrap }
SystemDictionary >> bootstrapCheck [
	"Invariants a saved image must satisfy."
	(self at: #Smalltalk) == self ifFalse: [ self error: 'Smalltalk is not bound to the system dictionary' ].
	((self at: #Transcript) respondsTo: #show:) ifFalse: [ self error: 'Transcript cannot show:' ]
]
