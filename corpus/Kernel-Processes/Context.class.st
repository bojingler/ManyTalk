"I am a view of one activation of a method or a block (spec §28.1): thisContext answers the one that evaluates it, and sender walks the logical stack of
its process, never a physical worker stack. I name the activation. I am no handle on its variables and none on where control goes.

What I am asked                                  | its own process, while it runs | afterwards               | another process
process, method, selector, pc, isBlockContext    | answered                       | answered                 | answered
isLive                                           | true                           | false                    | OwnershipError
receiver, tempAt:, variableNamed:, sender, home  | answered                       | InvalidContextOperation  | OwnershipError
tempAt:put:, return:, restart, copy and the like | InvalidContextOperation        | InvalidContextOperation  | OwnershipError

An activation is entered once and ends once, so I never become live again. No process transfers me: I belong to the one that runs the activation. Who keeps
me keeps none of its objects: the variables that its blocks share lie in a VariableEnvironment, which I don't refer to. Two questions about one activation
answer the same object. Of a home that had ended before anybody asked, pc is 0.

In the body of a child and of a safe callable home answers a HomeDescriptor, which tells the method that the block is written in, for that activation is
another's. tempNames there are the names of what the capture plan brought in, and no others (F-34.3-041). A block that stands in the code as the receiver
of value is an activation of its own where it names thisContext. The blocks of ifTrue:, whileTrue:, to:do: and the other control messages have none:
thisContext is the method's there."
Class {
	#name : #Context,
	#superclass : #IdentityObject,
	#category : 'Kernel-Processes'
}

{ #category : #'instance creation' }
Context class >> new [
	^ self shouldNotImplement
]

{ #category : #testing }
Context >> isLive [
	"Whether the activation runs: it has been entered and has not ended. OwnershipError for another process."
	<primitive: #contextIsLive>
	self primitiveFailed
]

{ #category : #accessing }
Context >> process [
	"The Process whose activation it is."
	<primitive: #contextProcess>
	self primitiveFailed
]

{ #category : #accessing }
Context >> sender [
	"The activation that sent the message creating the receiver, or nil at the bottom of the
	logical stack."
	<primitive: #contextSender>
	self primitiveFailed
]

{ #category : #accessing }
Context >> method [
	"The CompiledMethod (or CompiledBlock, for a block activation) being executed."
	<primitive: #contextMethod>
	self primitiveFailed
]

{ #category : #accessing }
Context >> receiver [
	<primitive: #contextReceiver>
	self primitiveFailed
]

{ #category : #accessing }
Context >> pc [
	"The bytecode offset of the next instruction. Of an activation that has ended or is another process's, the last one that was written down."
	<primitive: #contextPC>
	self primitiveFailed
]

{ #category : #accessing }
Context >> tempAt: index [
	"The index-th argument or temporary of the activation."
	<primitive: #contextTempAt>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #accessing }
Context >> variableNames [
	"The names of the arguments and temporaries, Symbols in the order of tempAt:, without the hidden ones of the compiler. They are the code's, so everybody may ask."
	^ (self method temps collect: [ :each | each first ]) reject: [ :each | each includes: $# ]
]

{ #category : #accessing }
Context >> variableNamed: aName [
	"What the argument or temporary aName holds now. Where blocks that are merged into the method have several of the name, the one that is meant where the
	activation is in its source. InvalidArgument without one, and where nobody can tell which."
	| temps indices |
	self isLive ifFalse: [ ^ self refuse: 'the activation of this context has ended: what it held can''t be read any more' ].
	temps := self method temps.
	indices := (1 to: temps size) asArray select: [ :i | ((temps at: i) at: 1) == aName asSymbol ].
	indices size = 1 ifTrue: [ ^ self tempAt: indices first ].
	indices isEmpty ifTrue: [ ^ InvalidArgument signal: self printString , ' has no variable ' , aName asString ].
	^ self tempAt: ((self indexOfVariable: aName asSymbol) ifNil: [
		^ InvalidArgument signal: self printString , ' has several variables ' , aName asString , ', and none of them here: tempAt: takes ' , indices printString ])
]

{ #category : #accessing }
Context >> tempNames [
	"The names of the bindings the activation imported from its lexical environment, as an
	Array of Symbols (§28.1): for a block activation, the immutable bindings and mutable cells of
	its capture manifest, nested blocks included (§6.8.3). Inside a boundary-invoked child these
	are exactly the bindings the capture plan established — a plan name must be a binding the
	block references, nothing else is imported (ADR-011 D.1; F-34.3-041) — so the omitted source
	temporaries and the home receiver are never named. A method activation imports nothing and
	answers an empty Array. The activation's own arguments and temporaries are reached by
	position (tempAt:). Pure: a read of compiled code."
	| code |
	code := self method.
	(code isKindOf: CompiledBlock) ifFalse: [ ^ Array new: 0 ].
	^ code captureManifest allBindingNames
]

{ #category : #accessing }
Context >> selector [
	"The selector of the method being executed; for the activation of a block that of the method the block
	is written in, since a block has none of its own. It is part of what identifies an activation, so it is
	answered after the exit too, and to another process than the activation's (§28.1)."
	^ self homeMethod selector
]

{ #category : #private }
Context >> homeMethod [
	"The CompiledMethod being executed, for a block the one it is written in: code, which says nothing
	about the activation that made the block (home)."
	| code |
	code := self method.
	^ (code isKindOf: CompiledBlock) ifTrue: [ code method ] ifFalse: [ code ]
]

{ #category : #accessing }
Context >> home [
	"The method activation a block activation belongs to; the receiver for a method activation.
	A HomeDescriptor for the body of a child — a future's, a task's, a fork's, a parallel callback's —
	or of a safe callable's invocation, and for the blocks made in it, and where a block of another
	process is evaluated: that activation isn't this process's, and a ^ there signals CannotReturn
	(§5.4, §6.8.8)."
	^ self primHome ifNil: [ HomeDescriptor ofBlock: self method ]
]

{ #category : #private }
Context >> primHome [
	"The home, or nil where it isn't this process's."
	<primitive: #contextHome>
	self primitiveFailed
]

{ #category : #testing }
Context >> isBlockContext [
	^ self method isKindOf: CompiledBlock
]

{ #category : #printing }
Context >> printOn: aStream [
	"The class of the receiver and the selector, as Array>>do:, after [] in for a block, however deep it is
	nested. Where the receiver can't be asked, it is the class of the method: of an activation that has
	ended or is another process's, and in the body of a child or of a safe callable."
	| class |
	(self method isKindOf: CompiledBlock) ifTrue: [ aStream nextPutAll: '[] in ' ].
	class := [ self primHome isNil ifTrue: [ self homeMethod methodClass ] ifFalse: [ self receiver class ] ]
		on: OwnershipError, InvalidContextOperation
		do: [ :e | e return: self homeMethod methodClass ].
	aStream print: class; nextPutAll: '>>'; nextPutAll: self selector
]

{ #category : #refused }
Context >> refuse: aText [
	"What §28.1 rejects: InvalidContextOperation with aText, and OwnershipError for another process, which isLive signals."
	self isLive.
	^ InvalidContextOperation signal: aText
]

{ #category : #refused }
Context >> tempAt: index put: anObject [
	"Refused: a variable changes by the code of its activation and of the blocks that capture it."
	^ self refuse: 'no context stores into a variable: only the code of the activation does'
]

{ #category : #refused }
Context >> variableNamed: aName put: anObject [
	^ self tempAt: 1 put: anObject
]

{ #category : #refused }
Context >> sender: aContext [
	^ self refuseChange
]

{ #category : #refused }
Context >> receiver: anObject [
	^ self refuseChange
]

{ #category : #refused }
Context >> method: aMethod [
	^ self refuseChange
]

{ #category : #refused }
Context >> pc: anInteger [
	^ self refuseChange
]

{ #category : #refused }
Context >> refuseChange [
	^ self refuse: 'a context changes nothing of its activation: calls and returns alone make the stack'
]

{ #category : #refused }
Context >> return [
	^ self refuseControl
]

{ #category : #refused }
Context >> return: anObject [
	^ self refuseControl
]

{ #category : #refused }
Context >> resume [
	^ self refuseControl
]

{ #category : #refused }
Context >> resume: anObject [
	^ self refuseControl
]

{ #category : #refused }
Context >> restart [
	^ self refuseControl
]

{ #category : #refused }
Context >> unwindTo: aContext [
	^ self refuseControl
]

{ #category : #refused }
Context >> terminate [
	^ self refuseControl
]

{ #category : #refused }
Context >> jump [
	^ self refuseControl
]

{ #category : #refused }
Context >> refuseControl [
	"Each way out of an activation runs the cleanup and settles the scopes that it leaves; a context has none."
	^ self refuse: 'no control goes where a context points: use ^, return: of an exception, or a restart'
]

{ #category : #refused }
Context >> copyStack [
	^ self copy
]
