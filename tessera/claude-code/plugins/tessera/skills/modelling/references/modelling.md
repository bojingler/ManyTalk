<!-- A copy of tessera/docs/modelling.md, its links as plain paths: the plugin carries it, since an
     installed plugin does not see the repository. Change both in the same commit (T36). -->

# Modelling an application for TESSERA

This page is for whoever designs an application's objects: what a home may hold, what crosses
its boundary, how deep immutability and the kernel's collections behave there, and what a turn
costs. Read `tessera/docs/guide.md` first; the bounds are `tessera/docs/profile.md`'s, and the
design record is `docs/maintain/adr/ADR-T01-tessera-remote-objects.md` (its sections B, D
and E).

## What a home holds

A home holds a root object and everything its fields reach. Every object it keeps is one of
three kinds (`TesseraObjectCodec`, ADR-T01 E.5):

| Kind | What | In the home | Outside it |
|---|---|---|---|
| **Residents** | instances of your subclasses of `TesseraObject` | each has an OID of the home, its identity for ever (§1.1.1, §1.1.2) | a stand-in (below) |
| **The kernel's collections** | `OrderedCollection`, `Array`, `Set`, `Dictionary`, `ByteBuffer`, exactly these classes and not their subclasses | each is an object of its own with an OID of the home, encoded by its contents (decision T16) | never: the home's own |
| **Values** | `nil`, `true`, `false`, an `Integer` of magnitude below 2^4096, a `Float`, a `Character`, a `String`, a `Symbol`, a `ByteArray`, an array literal such as `#(1 2)`, and a stand-in of another home's object | held by value; a stand-in held in a field is a bare OID (§1.1.1) | copied |

Arrays may hold arrays, about 2,000 deep: the encoding of a value stops at 4,096 levels, and an array
takes two.

Anything else in a field when the turn ends — a block, an instance of an ordinary class, a
`Fraction`, an instance of a declared value class — cannot be persisted: the request is recorded
as rejected (`#notPersistable`) and nothing it wrote is kept. So **every class whose instances a
home keeps is a subclass of `TesseraObject`**, including the ones no caller ever sees; the kernel's
five collections hold them, and values fill the fields. **Each of these classes is named in the home's
configuration** (`classes:`), the root's among them: an object of one that is not named is rejected in
the same way.

A small shop, with an item per label:

```tonel
Class {
	#name : #Shop,
	#superclass : #TesseraObject,
	#instVars : [ 'items' ],
	#category : 'Shop'
}

{ #category : #'instance creation' }
Shop class >> new [
	^ self basicNew setUp
]

{ #category : #initialization }
Shop >> setUp [
	items := Dictionary new
]

{ #category : #requests }
Shop >> stock: aLabel count: anInteger [
	"Restocking writes the item alone; a new label writes the Dictionary too."
	(items includesKey: aLabel)
		ifTrue: [ (items at: aLabel) restock: anInteger ]
		ifFalse: [ items at: aLabel put: (Item label: aLabel count: anInteger) ].
	^ (items at: aLabel) count
]

{ #category : #queries }
Shop >> labels [
	"A Set or a Dictionary iterates in an order of its image: sort what a caller sees."
	^ items keys sorted: [ :a :b | a <= b ]
]
```

`Item` is a `TesseraObject` subclass too, with `label` and `count`. A class of a home may not
define `identityHash`, `==`, `isRemote`, `instVarAt:`, `instVarAt:put:`, or `basicNew` on its
class side, or the home does not open (decision T47); `new` it may.

## Identity, stand-ins and the edge of a home

- **A resident's identity is its OID**, allocated from its home's reservation when the turn that
  publishes it commits. Its identity hash is derived from the OID, so it is the same on every
  replica.
- **Outside its home a resident is a stand-in**: a value of its OID and timeline, which crosses
  every boundary. It answers `==`, `=`, `hash`, `class`, `printString`, `isNil`, `oid` and
  `timeline` itself and forwards everything else (ADR-T01 D.3): outside a turn as a strict query of
  its home (§2.3), inside a turn of another home as a read of what was staged for the turn, where
  its request declared the object, and otherwise as a recorded rejection (§1.1.4, §1.2 rule 7).
- **Stand-ins compare by identity.** Where `a` or `b` is a stand-in, `a = b` is `a == b`, and a
  stand-in's `hash` is its OID's: no method of the class runs, and nothing is sent. So a `Set`, a
  `Dictionary` and `includes:` over stand-ins work without the home, and inside a turn a comparison
  declares nothing. Two objects that their class makes `=` by content are `=` in their home and
  differ through their stand-ins; a class whose objects are to be compared by content from outside
  offers a selector of its own. The weak collections refuse a stand-in.
- **A field may hold a stand-in of another home's object**, stored as its OID, so `aField class` is
  `TesseraObject` once the turn has committed, while `==` finds every stand-in of the object. Holding it is
  allowed; a turn that sends to it reads the object only where its request declared it for
  reading and it is deeply immutable, from a read-only copy of what was staged. A declared
  mutable object is `Rejected(CrossHomeTransaction)`, an undeclared one `Rejected(UndeclaredRead)`
  (§1.2 rule 7): whatever one request reads mutably and changes lives in one home.
- **A stand-in of a home's own resident** that arrives in a request's arguments is the resident
  inside the turn, and the resident a turn answers leaves as its stand-in.

So the home is the unit of atomicity: **whatever one request must change together lives in one
home**, and a home is one serial history, one request an entry (`maxBatch` 1), however many
replicas keep it (§1.2, §2.2).

## What crosses

A request's arguments, its result and its outbox instructions are values or live references
(§1.1.4, edition 18 R2, decision T16). An `Array` of them crosses as a tuple, which arrives
read-only, a reference in it as its object in the turn, or as a stand-in, as an argument by itself. An array literal crosses as itself; the two are never equal, whatever they hold
(array literals (`docs/understand/programming-model/array-literals.md`)), so compare an answer that is an
`Array` with `{ 1. 2 }` or `#(1 2) asArray`. A `Dictionary`, an `OrderedCollection` or a `Set` does not cross: a turn that answers
one is recorded as rejected (`#resultNotAValue`). Answer an `Array` instead, sorted where order
matters, or a tuple of pairs. What crosses is of exactly the classes named: an instance of a subclass of
`Array` is refused, as an argument before anything is sent, as an answer as above. An instruction is a tuple too, built by a class-side method (the
example's `TesseraShipOrder for:` answers `{ #shipOrder. anOrderId }`).

The encoding has no form yet for a `Fraction`, a declared value class, or a collection other than
a tuple (`TesseraValues`); the port's edition adds data types as they are needed (decision T6).
Until then keep money as an `Integer` of its smallest unit, a ratio as two integers, a record as a
tuple of its fields.

## Deep immutability

§1.1.3's three messages, understood by every object inside a turn (decision T23):

- `publishDeeplyImmutable` freezes an object the turn made, with the unpublished objects it
  reaches, and publishes them with the turn whether or not anything else holds them. Each may
  hold only values, frozen objects and deeply immutable objects of the home. Sent to a value or a
  deeply immutable object it answers it unchanged. Sent to a published mutable object it is
  refused, `Rejected(ImmutabilityViolation)`: there is no conversion in place.
- `deeplyImmutableCopy` copies a graph into new frozen objects, sharing its values and deeply
  immutable parts.
- `isDeeplyImmutable` answers the flag; sent to a stand-in from outside a turn, it is a strict
  query.

A **value** is as immutable as the objects it holds. A number or a string holds none and answers
`true`; a value of a class of your own that holds an `OrderedCollection` or a mutable remote object,
itself or in another value, answers `false`. `publishDeeplyImmutable` sent to such a value goes to what
it holds, and `deeplyImmutableCopy` is refused.

The home keeps the flag and writes it into the object's version, so every replica and every
recovery sets it again. A turn that changes a frozen object, or freezes a graph that holds a
published mutable object, is recorded as `Rejected(ImmutabilityViolation)` and changes nothing,
even when the application's own handler catches the signal.
This is enforced when the turn ends, not at the store, so a store of an equal value goes unseen
(profile difference 10). Each object frozen or copied is charged a step of the turn's work.

Make deeply immutable what is published once and read often: a catalogue entry, a price list,
terms of sale. From Phase 0b these are what another home's turn may read, staged (§1.1.3).

## The kernel's collections, and the hashed order

- Exactly the five classes above persist; the kernel has no `SortedCollection`. `sorted:`
  answers a sorted `Array` of any collection.
- **A `Set` or a `Dictionary` is encoded by its contents**, in the order of their encodings'
  bytes, and rebuilt on each replica (ADR-T01 E.4). Its iteration order, though, belongs to the
  image: ManyTalk salts the hashes of values per image, while TESSERA derives them from OIDs.
  So two replicas, or a leader and the next, iterate one `Dictionary` in different orders.
- **The replicas still agree**, since they apply the recorded change and never run the turn
  again. What differs is a choice: a result, an instruction or a decision taken from iteration
  order is the leader's of the moment, and a query on another leader may list in another order.
  **Sort what a caller sees or a decision takes** (`sorted:`), or keep an `OrderedCollection`
  where the order is part of the model (profile difference 8).
- **A key is found by what it holds**, in the turn and after it, where its equality is that of its
  contents: an `Array`, an `OrderedCollection`, a `Set`, a `Dictionary`, a `ByteBuffer`, and an object whose
  class defines `=` and `hash`.
- **To change a key, take it out, change it and put it back**, or change it and send `rehash` to the
  collection, in the same request or in a later one. `at:put:` alone, without `removeKey:` before the
  change, does not put it back. A key that is only changed stays where it was
  placed at the replicas that go on, and one that is rebuilt places it anew: the two answer
  differently until then. Nothing is lost by it. Where a class's own `hash` reads other objects, a
  change of one of these is a change of the key. So is the publishing of an object that a key already names: a caller can send
  a reference to an object that does not exist yet. So send something to an object that a caller names before it becomes part of
  a key: where nothing is published under the reference, the request is rejected.
- **What has no place.** A key that can no longer be placed, because it holds itself, because its class's `hash` fails, or
  because its hash reads more than a million objects and values, which no turn could do either,
  stays in its collection with its value, and is not found; a turn that makes the collection grow
  is rejected. The way out is a new collection, filled from the old one by `keysAndValuesDo:` or
  `do:` without the keys that are broken. Every other key is found, at each replica alike, whatever
  else the home holds.

## What a turn costs

A turn is charged toward the transition bound, 960 KiB (edition 18 R5.5):

| Charged | Not charged |
|---|---|
| the encoded binding (the request's operation and its arguments) | what the turn reads |
| 32 bytes for each dependency | the objects it makes and drops |
| **every published object it stored into, encoded whole as it stands when the turn ends** | the key, the receipt's fixed parts, the entry's framing (the 64 KiB between the bound and the 1 MiB entry) |
| every object it publishes | |
| its result or rejection, encoded | |
| for each effect, the request's key and binding again, its instruction, and 128 bytes | |

A turn recorded as rejected is charged its binding, its dependencies and its rejection only.
**A store into a kernel collection counts as a store into that collection**, which is charged and
logged whole: in the shop above, restocking an item writes the item, about 60 bytes (edition
16's OBJ-01, an object of two fields, is 63), while a new label writes the item and the whole
`Dictionary`. An encoded stored reference takes 19 bytes, an integer 1 to 9 (1 below 24, 5 below
2^32), a string its UTF-8 length and 3 to 5; so a collection a turn stores into can hold about
50,000 references before its encoding alone passes the bound. Passing it is
`NotAdmitted(LimitExceeded(transitionBytes))`, recorded nowhere. Reading costs work instead:
1,000,000 steps a turn (`LimitExceeded(turnWork)`). What a turn allocates on the way may be 256 MiB, dropped or kept,
and its deeply immutable copies together 4 MiB as they are stored (`LimitExceeded(privateAllocation)`).

**A turn's cost grows with what it writes, not with the size of its home.**

## What an effect promises

An effect is an instruction a turn leaves for a recipient outside the home: an order to place, a
mail to send. The turn enqueues it in its home's outbox, as a self-contained item recorded in the
same entry as the request's completion (§1.5, §2.4), so a committed answer means that the effect
will be delivered, not that it has been. The receipt names each effect by its effect ID.

After the commit the home's leader registers the key's complete association with the journal
before anything is dispatched, has the journal authorize each attempt, dispatches the instruction
under its effect ID, and records what came of it; once the journal acknowledges the resolution,
the item leaves the outbox (§6.4.1). That a recipient acts once is the recipient's part:

- **A recipient with atomic idempotency** creates what an effect ID names only if nothing exists
  under it (§6.4.2). An attempt whose outcome is unknown, a lost reply, is then simply tried again
  under the same ID. Make recipients so where you can.
- **A recipient without it** gets one attempt at a time. An attempt whose outcome is unknown makes
  the item `UnresolvedDelivery`: it is never retried blindly, and waits for an operator's
  reconciliation, which resolves it or authorizes one more attempt (§6.4.5).

The outbox is bounded: a request whose effects do not fit what is left of its home's outbox quota
(Appendix A: 32 MiB a home, 256 MiB a group; on a node, whose store has 64 MiB, a home's share of 8 MiB
for all that it holds comes first) is refused `NotAdmitted(OutboxBacklogExceeded)` after
its evaluation, and nothing is recorded under its key; work without effects goes on (§2.4). So
keep instructions small, and do not let a turn's correctness depend on when its effect arrives.
In Phase 0 the outbox runs against a test journal and a test recipient (NonProduction mode); how
to run it is `tessera/docs/deploying.md`, how to test it `tessera/docs/testing.md`.

## Designing small turns

1. **Give what changes on its own an object of its own**: a resident per item, account or order,
   so that a change writes it alone.
2. **Keep the collections turns add to small, or split them**: a `Dictionary` of buckets, each a
   `Dictionary` keyed by a prefix of the key, so that an insertion writes one bucket.
3. **Bound what grows**: an append-only history is capped, or rolled into a new collection per
   period.
4. **Send identifiers, not documents**: a binding is at most 8 KiB.
5. **Answer summaries or pages**: a result is at most 64 KiB; page a large read over queries.
6. **Keep effects few**: 16 instructions a request, 64 KiB in all; one instruction is one action
   for its recipient.
7. **Find, don't scan**: keep an index in the home rather than walking a large collection within
   the work bound.
8. **Put together what one request changes together, and nothing more**: a home's throughput is
   that of its one serial history.

How to test a design under faults is `tessera/docs/testing.md`; every bound, and what passing it
answers, is `tessera/docs/profile.md`.
