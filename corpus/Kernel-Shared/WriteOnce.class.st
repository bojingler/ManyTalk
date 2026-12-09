"I am the write-once facility behind the once form of class-side bindings (Foundation §4.9.1;
ADR-014's D19 amendment, item 2; ADR-019 K.1; ADR-021 F.1, slice WS-C8.1): one SharedStorage cell
that is unbound until a first store, which wins once and for all, and a rule that computes the
value when a read finds the cell unbound. The standard form, which the once marker is a shortcut
for (decision D6; the compiler of WS-B7.1 emits exactly this):

	'once Default := [ self defaultLabel ]'      Default := WriteOnce rule: [ self defaultLabel ]   ""in the class-side initialize, at boot""
	    Default                                       Default value       ""the rule once, in the reading process""
	    Default := x                                  Default value: x    ""ImmutableError once bound""

rule: takes a block of no argument — made a SafeCallable (§6.9), so its self is the class whose
initialize built it and every binding it captures must be shareable (InvalidCapture otherwise) —,
a SafeCallable, or nil, the rule that binds nil. The rules (ADR-019 K.1, realised here instead of
in the binding so that the marker is a true shortcut):

- value answers the cell's value when it is bound: one shared read (9-19 ns; inside a transaction
  a read-set entry, harmless since a bound cell never changes). K.1's untracked acquire load of a
  bound cell is deferred as an optimisation (a writeOnceValue primitive, a stream default).
- A read that finds the cell unbound evaluates the rule in the reading process — inside the
  transaction when there is one: the rule's effects are the attempt's, and its failure leaves the
  cell unbound and is an exception where it was signalled — and then publishes the result with one
  Transaction atomic: of read-check-store, the compare-and-swap of K.1: the first store wins, and a
  reader whose store lost answers the winner's value. Outside a transaction two racing readers may
  both evaluate the rule; one result is published. Inside a transaction the store is tentative,
  published with the outer commit; a commit that finds another first store won retries the whole
  transaction, which re-reads the winner (§4.9.1: 'a first store inside a transaction is published
  with the transaction').
- value: publishes the same way and fails with ImmutableError before effect when the cell is
  bound — inside the transaction that read it as bound, or in the caller after the attempt that
  found it bound aborted.
- isBound answers whether the cell holds a value.
- The stored value is boundary validated for repeated sharing (BoundaryViolation otherwise, the
  cell unchanged; ADR-011 E.3): a value, a read-only literal, a class, an actor reference, a
  SharedReference, a shared-region object pass; a fresh identity object of the reading process
  does not — so a rule such as [ self new ] serves a value class or an allocation into a shared
  region, not a process-owned instance.

The unbound marker is WriteOnce unbound, a private object the class-side initialize allocates at
boot in region 0 (an instance of mine that is never bound to anything); it is what an unbound cell
holds, E.3 admits it into the cell, and I never answer it to a caller — so nil is bindable like
any value. No runtime change was needed. At boot the facilities are the boot process's region-0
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
	"An unbound cell whose rule binds nil."
	^ self rule: nil
]

{ #category : #'instance creation' }
WriteOnce class >> rule: aRuleOrNil [
	"An unbound cell whose first read evaluates aRuleOrNil — a block of no argument (made a
	SafeCallable: every captured binding must be shareable, InvalidCapture otherwise), a
	SafeCallable, or nil for the rule that binds nil. InvalidArgument for anything else or a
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
	"The SafeCallable a read while unbound evaluates, or nil for the rule that binds nil."
	^ rule
]

{ #category : #accessing }
WriteOnce >> value [
	"The cell's value: one shared read when bound; else the rule evaluated in this process —
	inside the current transaction when there is one — and published so that the first store
	wins, the winner's value answered (ADR-019 K.1; ADR-021 F.1)."
	| current |
	current := cell at: 1.
	current == Unbound ifFalse: [ ^ current ].
	^ self publish: self evaluateRule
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
	"Whether the cell holds a value (nil included)."
	^ (cell at: 1) ~~ Unbound
]

{ #category : #private }
WriteOnce >> evaluateRule [
	"The rule's value in the reading process, or nil without a rule."
	^ rule isNil ifTrue: [ nil ] ifFalse: [ rule value ]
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
