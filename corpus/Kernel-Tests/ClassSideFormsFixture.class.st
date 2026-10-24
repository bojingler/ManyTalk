"Fixture of ClassSideStateTest's forms legs (ADR-021 F.1; spec §4.9.1, §6.3, §6.4): the
class-side forms declared with the shortcut, one per form the corpus has today.

- Cache is local with a rule: every process reads and stores a Dictionary of its own, the block
  evaluated on the process's first access (ProcessLocal fresh:); the shortcut Cache at: key is
  Cache value at: key, Cache := aDictionary is Cache value: aDictionary (cache:).
- Count is local without a rule: nil in every process until it stores (ProcessLocal default: nil).
- Current is dynamic: nil outside an extent, current:during: binds it for the extent in the
  current process (DynamicBinding default: nil); a store Current := x is a compile error, so no
  method here writes one — the test compiles it to see the refusal.
- tally is a local class-side instance variable: every class side of the hierarchy, this class
  and ClassSideFormsFixtureChild, has a facility of its own, bound by each class's generated
  initializeDeclaredBindings.
- Seen is a constant the class-side initialize binds to the class name of what it finds in
  Cache: #Dictionary, which shows that initializeDeclaredBindings ran before initialize.

- Default, Chosen, Pending and Inside are once (WS-C8.1's WriteOnce; ADR-019 K.1), one per leg
  of the test, because a once binding binds for the whole session: Default's rule runs in the
  first reading process and counts its runs in the var class variable DefaultRuns (defaultRule);
  Chosen and Pending are bound by their first store (chosen:, pending:), Pending's inside a
  transaction; Inside's rule answers whether it runs inside a transaction. Every rule answers a
  value — F.1's example [ self new ] would make an instance of this identity class in the reading
  process, which the shared cell refuses (BoundaryViolation, ADR-011 E.3).

The bindings holding the facilities are sealed constants: the shortcut
hides the facilities, so a method of this class never names ProcessLocal or DynamicBinding — the
generated class-side initializeDeclaredBindings does, and the browser shows it as derived."
Class {
	#name : #ClassSideFormsFixture,
	#superclass : #IdentityObject,
	#classVars : [ 'local Cache := [ Dictionary new ]', 'local Count', 'dynamic Current := nil', 'Seen', 'once Default := [ self defaultRule ]', 'var DefaultRuns', 'once Chosen := [ #fromRule ]', 'once Pending := [ #fromRule ]', 'once Inside := [ Transaction isActive ]' ],
	#classInstVars : [ 'local tally := [ 0 ]' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
ClassSideFormsFixture class >> initialize [
	"Boot phase (Smalltalk bootstrapClasses), after the generated initializeDeclaredBindings
	bound the facilities: Seen records the class of the boot process's Cache — a Dictionary from
	the rule — as the witness of that order. DefaultRuns, a cell, starts at 0."
	Seen := Cache class name.
	DefaultRuns := 0
]

{ #category : #accessing }
ClassSideFormsFixture class >> default [
	"The once value (the shortcut: Default is Default value): the rule's result, computed by the
	session's first reader."
	^ Default
]

{ #category : #accessing }
ClassSideFormsFixture class >> defaultRule [
	"Default's rule, run in the reading process: count the run and answer the reader's name."
	DefaultRuns := DefaultRuns + 1.
	^ Processor activeProcess name
]

{ #category : #accessing }
ClassSideFormsFixture class >> defaultRuns [
	"How many times Default's rule ran."
	^ DefaultRuns
]

{ #category : #accessing }
ClassSideFormsFixture class >> chosen [
	^ Chosen
]

{ #category : #accessing }
ClassSideFormsFixture class >> chosen: anObject [
	"The once store (the shortcut: Chosen := x is Chosen value: x): ImmutableError once bound."
	Chosen := anObject
]

{ #category : #accessing }
ClassSideFormsFixture class >> pending [
	^ Pending
]

{ #category : #accessing }
ClassSideFormsFixture class >> pending: anObject [
	Pending := anObject
]

{ #category : #accessing }
ClassSideFormsFixture class >> inside [
	"Inside's value: whether its rule ran inside a transaction."
	^ Inside
]

{ #category : #accessing }
ClassSideFormsFixture class >> seen [
	^ Seen
]

{ #category : #accessing }
ClassSideFormsFixture class >> cache [
	"The current process's Dictionary (the shortcut: Cache is Cache value)."
	^ Cache
]

{ #category : #accessing }
ClassSideFormsFixture class >> cache: aDictionary [
	"Replace the current process's Dictionary (the shortcut: a store is Cache value: aDictionary)."
	Cache := aDictionary
]

{ #category : #accessing }
ClassSideFormsFixture class >> cacheAt: key [
	^ Cache at: key ifAbsent: [ nil ]
]

{ #category : #accessing }
ClassSideFormsFixture class >> cacheAt: key put: anObject [
	^ Cache at: key put: anObject
]

{ #category : #accessing }
ClassSideFormsFixture class >> count [
	^ Count
]

{ #category : #accessing }
ClassSideFormsFixture class >> count: anInteger [
	Count := anInteger
]

{ #category : #accessing }
ClassSideFormsFixture class >> current [
	"The current process's binding of Current, or nil outside an extent."
	^ Current
]

{ #category : #accessing }
ClassSideFormsFixture class >> current: anObject during: aBlock [
	"Bind Current to anObject for aBlock's extent in the current process (the facility's
	value:during:, which the shortcut leaves unchanged)."
	^ Current value: anObject during: aBlock
]

{ #category : #accessing }
ClassSideFormsFixture class >> tally [
	^ tally
]

{ #category : #accessing }
ClassSideFormsFixture class >> tally: anInteger [
	tally := anInteger
]

{ #category : #accessing }
ClassSideFormsFixture >> current [
	"The instance side sees the class variable and its form alike."
	^ Current
]

{ #category : #accessing }
ClassSideFormsFixture >> cacheAt: key [
	^ Cache at: key ifAbsent: [ nil ]
]
