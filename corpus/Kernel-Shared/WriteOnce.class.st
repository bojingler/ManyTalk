"I am the write-once facility behind the once form of class-side bindings (Foundation §4.9.1;
ADR-014's D19 amendment, item 2; ADR-019 K.1; ADR-021 F.1, slice WS-C8.1): one SharedStorage cell
that is unbound until a first store, which wins once and for all, and mostly a rule that computes
the value when a read finds the cell unbound. The standard form, which the once marker is a shortcut
for (decision D6; the compiler of WS-B7.1 emits exactly this):

	'once Default := [ self defaultLabel ]'      Default := WriteOnce rule: [ self defaultLabel ]   ""in the class-side initialize, at boot""
	    Default                                       Default value       ""the rule once, in the reading process""
	    Default := x                                  Default value: x    ""ImmutableError once bound""

rule: takes a block of no argument — made a SafeCallable (§6.9), so its self is the class whose
initialize built it and every binding it captures must be shareable (InvalidCapture otherwise) —,
a SafeCallable, or nil for a cell without a rule, which new answers too:

	'once Settings'                              Settings := WriteOnce new                  ""in the class-side initialize, at boot""
	    Settings := aValue                            Settings value: aValue                ""a program that starts makes the first store""
	    Settings                                      Settings value                        ""UnboundBinding before it""

The rules (§4.9.3-4.9.5; ADR-019 K.1, realised here instead of in the binding so that the marker is
a true shortcut):

- value answers the cell's value when it is bound: one shared read (9-19 ns; inside a transaction
  a read-set entry, harmless since a bound cell never changes). K.1's untracked acquire load of a
  bound cell is deferred as an optimisation (a writeOnceValue primitive, a stream default).
- A read of an unbound cell without a rule signals UnboundBinding and stores nothing.
- A read that finds the cell unbound evaluates its rule in the reading process — inside the
  transaction when there is one: the rule's effects are the attempt's, and its failure leaves the
  cell as it is and is an exception where it was signalled — and then publishes the result with one
  Transaction atomic: of read-check-store, the compare-and-swap of K.1: the first store wins, and a
  reader whose store lost, or whose rule stored into the cell itself, answers the cell's value. No
  reader waits for another: outside a transaction racing readers may each evaluate the rule, and
  each evaluation's writes remain while one result is published. Inside a transaction the store is
  tentative, published with the outer commit; a commit that finds another first store won retries
  the whole transaction, which re-reads the winner. So a rule computes its result and writes
  nothing else.
- A read of the cell by its own rule while the cell is unbound — directly, through another cell's
  rule, or in a structured child of the rule — signals RecursiveInitialization at that read.
- A rule may do what a transaction may do, whoever reads first (§4.9.5): external I/O, an actor
  send, a region's creation, an independent process, a task scope signal TransactionEffectError at
  the operation, outside a transaction as inside one. An initialization that needs such an effect
  has no rule; ordinary code performs it and makes the first store.
- value: publishes the same way and fails with ImmutableError before effect when the cell is
  bound — inside the transaction that read it as bound, or in the caller after the attempt that
  found it bound aborted.
- isBound answers whether the cell holds a value. It evaluates no rule.
- The stored value is boundary validated for repeated sharing (BoundaryViolation otherwise, the
  cell unchanged; ADR-011 E.3): a value, a read-only literal, a class, an actor reference, a
  SharedReference, a shared-region object pass; a fresh identity object of the reading process
  does not — so a rule such as [ self new ] serves a value class or an allocation into a shared
  region, not a process-owned instance.

The unbound marker is WriteOnce unbound, a private object the class-side initialize allocates at
boot in region 0 (an instance of mine that is never bound to anything); it is what an unbound cell
holds, E.3 admits it into the cell, and I never answer it to a caller — so nil is bindable like
any value. At boot the facilities are the boot process's region-0
objects, shareable by every later process; a class defined in the image (WS-A11.1's classDefine,
ADR-021 C.8, the owner's decision D37 question 16) receives its once facilities from the
declaration path, allocated into region 0 and stored into the fresh bindings before
initializeDeclaredBindings runs — the instance layout that path builds is mine: cell, a read-write
SharedReference of one cell holding WriteOnce unbound, and rule, a SafeCallable of no argument or
nil. A WriteOnce an application allocates itself is owned by the allocating process and crosses
no boundary; one allocated inside a SharedRegion allocateDuring: is shared like a region-0 one.

Copying (slice WS-K72, D178): copy is refused (shouldNotImplement) — a shallow copy of me would
share my cell, a second facade over the same one binding, and copy nothing; read value instead —,
and deepCopy answers me, a facility of the shared domain (D174 (3))."
Class {
	#name : #WriteOnce,
	#superclass : #IdentityObject,
	#instVars : [ 'cell', 'rule' ],
	#classVars : [ 'Unbound' ],
	#category : 'Kernel-Shared'
}

{ #category : #'class initialization' }
WriteOnce class >> initialize [
	"Boot phase (ADR-014 §1): the unbound marker, a region-0 object nothing else is."
	Unbound := self basicNew
]

{ #category : #private }
WriteOnce class >> unbound [
	"The private marker an unbound cell holds; never answered by value."
	^ Unbound
]

{ #category : #'instance creation' }
WriteOnce class >> new [
	"An unbound cell without a rule: a read before the first store signals UnboundBinding."
	^ self rule: nil
]

{ #category : #'instance creation' }
WriteOnce class >> rule: aRuleOrNil [
	"An unbound cell whose first read evaluates aRuleOrNil — a block of no argument (made a
	SafeCallable: every captured binding must be shareable, InvalidCapture otherwise), a
	SafeCallable, or nil for a cell without a rule. InvalidArgument for anything else or a
	rule that takes arguments; TransactionEffectError inside a transaction (the cell's creation).
	An Error before the marker exists: Smalltalk bootstrapClasses initialises WriteOnce before
	a class whose class-side initialize builds one, because it walks the subclasses in the
	lowering's order and Kernel-Shared is lowered before every package that requires it — the
	guard makes any other order fail loudly at boot instead of binding a cell to nil."
	| callable |
	Unbound isNil ifTrue: [ ^ self error: 'WriteOnce rule: before WriteOnce initialize ran: the boot phase initialises Kernel-Shared before its users' ].
	callable := aRuleOrNil isNil
		ifTrue: [ nil ]
		ifFalse: [
			(aRuleOrNil isBlock or: [ aRuleOrNil isKindOf: SafeCallable ])
				ifFalse: [ ^ InvalidArgument signal: 'a WriteOnce rule is a block of no argument, a SafeCallable or nil' ].
			aRuleOrNil asSafeCallable ].
	(callable notNil and: [ callable numArgs ~= 0 ])
		ifTrue: [ ^ InvalidArgument signal: 'a WriteOnce rule takes no argument' ].
	^ self basicNew setCell: (SharedStorage size: 1 initial: Unbound) rule: callable
]

{ #category : #initialization }
WriteOnce >> setCell: aSharedReference rule: aSafeCallableOrNil [
	cell := aSharedReference.
	rule := aSafeCallableOrNil
]

{ #category : #accessing }
WriteOnce >> rule [
	"The SafeCallable a read while unbound evaluates, or nil for a cell without a rule."
	^ rule
]

{ #category : #accessing }
WriteOnce >> value [
	"The cell's value: one shared read when bound; else the rule evaluated in this process —
	inside the current transaction when there is one — and published so that the first store
	wins, the winner's value answered (§4.9.3; ADR-019 K.1; ADR-021 F.1). UnboundBinding without a
	rule, RecursiveInitialization in the rule's own evaluation (§4.9.4)."
	| current |
	current := cell at: 1.
	current == Unbound ifFalse: [ ^ current ].
	rule isNil ifTrue: [ ^ UnboundBinding signal: 'the write-once binding has no value yet, and no rule that gives it one' ].
	^ self publish: (self valueOfRule: rule)
]

{ #category : #accessing }
WriteOnce >> value: anObject [
	"Bind the cell to anObject and answer it: ImmutableError before effect when the cell is bound
	(§4.9.1), BoundaryViolation for a value not admissible for repeated sharing. Inside a
	transaction the store is published with the outer commit (K.1)."
	Transaction atomic: [
		(cell at: 1) == Unbound ifFalse: [ ImmutableError signal: 'the write-once cell is already bound' ].
		cell at: 1 put: anObject ].
	^ anObject
]

{ #category : #testing }
WriteOnce >> isBound [
	"Whether the cell holds a value (nil included). Evaluates no rule."
	^ (cell at: 1) ~~ Unbound
]

{ #category : #private }
WriteOnce >> valueOfRule: aSafeCallable [
	"aSafeCallable, my rule, evaluated in this process as a rule: held to what a transaction may do
	(§4.9.5), and in progress until it answers or fails. The primitive fails when an evaluation of my
	rule is in progress already, in this process or in the one it is a structured child of: this
	read is a nested one (§4.9.4)."
	<primitive: #writeOnceRuleValue>
	^ RecursiveInitialization signal: 'the initialization rule of a write-once binding read the binding while it was unbound'
]

{ #category : #private }
WriteOnce >> publish: anObject [
	"One Transaction atomic: of read-check-store, the compare-and-swap of ADR-019 K.1: bind
	anObject when the cell is still unbound and answer the cell's value afterwards — anObject, or
	the value another first store won with. Inside an enclosing transaction the store is
	tentative and published with the outer commit; a commit that finds the cell changed retries
	the whole transaction, which re-reads the winner."
	^ Transaction atomic: [
		| current |
		current := cell at: 1.
		current == Unbound
			ifTrue: [
				cell at: 1 put: anObject.
				anObject ]
			ifFalse: [ current ] ]
]

{ #category : #printing }
WriteOnce >> printOn: aStream [
	aStream nextPutAll: 'a WriteOnce('; nextPutAll: (self isBound ifTrue: [ 'bound' ] ifFalse: [ 'unbound' ]); nextPut: $)
]

{ #category : #copying }
WriteOnce >> copy [
	"Refused (slice WS-K72, D178): a copy of me has no meaning — a shallow copy would share my
	cell, a second facade over the same one binding, and copy nothing; read value instead."
	^ self shouldNotImplement
]

{ #category : #copying }
WriteOnce >> deepCopyInto: copies [
	"A protocol object: my own deep copy (D174 (3)), where copy is refused."
	^ self
]

{ #category : #copying }
WriteOnce >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
