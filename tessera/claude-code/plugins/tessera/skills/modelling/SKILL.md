---
name: modelling
description: >-
  Designing a TESSERA application's objects on ManyTalk: what a home may hold (residents,
  instances of TesseraObject subclasses; the kernel's OrderedCollection, Array, Set, Dictionary
  and ByteBuffer; values), why every class a home keeps subclasses TesseraObject, what is
  rejected as #notPersistable or #resultNotAValue, stand-ins and OIDs at the edge of a home,
  which values cross (no Fraction, Dictionary or declared value class yet: tuples instead), deep
  immutability (publishDeeplyImmutable, deeplyImmutableCopy, isDeeplyImmutable,
  ImmutabilityViolation), the hashed order of a Set or Dictionary that differs per replica and
  leader (sort with sorted:), and what a turn is charged toward the 960 KiB transition bound —
  every published object it stores into, whole, a kernel collection included — with the profile's
  other bounds, what an effect promises (delivery after the commit, recipients idempotent by
  effect ID, UnresolvedDelivery, OutboxBacklogExceeded) and how to design small turns. Use when
  defining or changing a TesseraObject
  subclass or a home's root, choosing collections or the fields of remote objects, deciding what
  a request answers or enqueues, splitting state across objects or homes, or when a request is
  rejected as not persistable, not a value or an immutability violation, or refused with
  LimitExceeded(transitionBytes).
---

# Modelling a TESSERA application

How to shape the objects a home keeps so that every request can be persisted, answered and kept
small. Writing and retrying requests is `tessera:requests`; testing under faults is
`tessera:testing`. The image is reached through the `manytalk` plugin's server, and its rules
(`manytalk:workflow`, `manytalk:language`) hold here too. The full page, with the reasons, is
[references/modelling.md](references/modelling.md).

## What a home may hold

| In a field | Is | Leaves the home |
|---|---|---|
| an instance of a `TesseraObject` subclass | a resident, with an OID of the home | as a stand-in |
| an `OrderedCollection`, `Array`, `Set`, `Dictionary` or `ByteBuffer` (exactly these classes) | an object of the home with an OID, encoded by its contents | never |
| `nil`, a Boolean, an `Integer` below 2^4096, a `Float`, a `Character`, a `String`, a `Symbol`, a `ByteArray`, a stand-in of another home's object | a value | copied |
| anything else: a block, an ordinary class's instance, a `Fraction`, a declared value class's instance | not persistable | the request is recorded as rejected, `#notPersistable` |

So **every class whose instances a home keeps subclasses `TesseraObject`**, even when no caller
sees it. Create instances with `new` on the class side (`^ self basicNew setUp`); never define
`identityHash`, `==`, `isRemote`, `instVarAt:`, `instVarAt:put:` or a class-side `basicNew` in
such a class, or the home does not open. Define classes and methods with the image's code tools
(`define_class` with the full comment, `save_method` with its category).

## What crosses

Arguments, results and outbox instructions are values or live references. An `Array` crosses as
a read-only tuple; a `Dictionary`, `OrderedCollection` or `Set` does not, and a turn answering one
is recorded as rejected, `#resultNotAValue`. There is no form yet for a `Fraction` or a declared
value class: keep money as an `Integer` of its smallest unit, a record as a tuple of its fields.

```smalltalk run
| crosses |
crosses := [ :v | [ TesseraValues encode: v. true ] on: TesseraEncodingError do: [ :e | false ] ].
{ crosses value: #(#shipOrder 'order-1' 3). crosses value: 1.5. crosses value: 1/2.
  crosses value: (Dictionary new at: #a put: 1; yourself). crosses value: (OrderedCollection with: 1) }
"=> #(true true false false false)"
```

An outbox instruction is a tuple built by a class-side method, as `TesseraShipOrder for:` answers
`#(#shipOrder anOrderId)`.

## Stand-ins and the edge of a home

- Outside its home a resident is a **stand-in**, its OID and timeline. It answers `==`, `hash`,
  `class`, `printString`, `isNil`, `oid` and `home` itself; everything else is a strict query of
  its home when sent from outside a turn; inside a turn it reads what was staged where the request
  declared the object for reading, and is otherwise recorded as `Rejected(UndeclaredRead)` (or
  `Rejected(CrossHomeTransaction)` for a declared mutable object).
- A field may **hold** a stand-in of another home's object; a turn **reads** it only where its
  request declared it, and only a deeply immutable one, from a read-only copy of what was staged.
- So **whatever one request changes together lives in one home**.

## Deep immutability

- `publishDeeplyImmutable` freezes and publishes an object the turn made, with what it reaches
  (only values, frozen objects and deeply immutable objects of the home). On a value or a deeply
  immutable object it answers it unchanged; on a published mutable object it is
  `Rejected(ImmutabilityViolation)`.
- `deeplyImmutableCopy` copies a graph into new frozen objects.
- `isDeeplyImmutable` answers the flag.
- A later turn that changes a frozen object is `Rejected(ImmutabilityViolation)`, even when the
  application catches the signal. It is found when the turn ends: a store of an equal value is
  not seen.

Use it for what is published once and read often: catalogue entries, price lists, terms.

## The hashed order

A `Set` or `Dictionary` iterates in an order of its image, which differs between replicas and
from one leader to the next. The replicas still agree, since they apply recorded changes; but a
result, an instruction or a decision taken from that order is the leader's of the moment. **Sort
what a caller sees or a decision takes**:

```smalltalk run
(Set withAll: #('pear' 'apple' 'fig')) sorted: [ :a :b | a <= b ]
"=> #('apple' 'fig' 'pear')"
```

The kernel has no `SortedCollection`; keep an `OrderedCollection` where the order belongs to the
model.

## What a turn costs

Toward the transition bound, 960 KiB (edition 16 R5.5), a turn is charged:
- its binding;
- every published object it stored into, **encoded whole**;
- every object it publishes;
- its result;
- each effect.

**A store into a kernel collection is a store into the whole collection.** Restocking an item
that is a resident writes about 60 bytes; adding a key to a `Dictionary` of 10,000 items writes
the whole `Dictionary`. A stored reference encodes in 19 bytes, so a collection that turns store
into passes the bound at about 50,000 references. Past the bound the request is
`NotAdmitted(LimitExceeded(transitionBytes))` and recorded nowhere.

The other bounds (`TesseraProfile`):

| Bound | Value |
|---|---|
| binding | 8 KiB |
| result | 64 KiB |
| effects | 16, 64 KiB in all |
| entry | 1 MiB |
| turn work | 1,000,000 steps |

## What an effect promises

An outbox instruction is recorded with the request's completion, so a committed answer means it
will be delivered, not that it has been; the receipt names each effect by its effect ID. The
home's leader registers the key's effects with the journal, has each attempt authorized,
dispatches under the effect ID and records the outcome. A recipient with atomic idempotency
(create only if nothing exists under the ID) makes a lost reply safe to retry; one without it gets
one attempt at a time, and an unknown outcome leaves the item `UnresolvedDelivery` until an
operator reconciles it. Make recipients idempotent by effect ID where you can. A request whose
effects do not fit the outbox quota (32 MiB a home, 256 MiB a group) is
`NotAdmitted(OutboxBacklogExceeded)`, recorded nowhere, while work without effects goes on. See
[references/modelling.md](references/modelling.md), 'What an effect promises'.

## Designing small turns

1. A resident for each thing that changes on its own: an item, an account, an order.
2. Collections that turns add to kept small, or split into buckets (a `Dictionary` of
   `Dictionary`s by a prefix of the key).
3. Growing histories capped or rolled over by period.
4. Identifiers in requests, not documents; summaries or pages in answers.
5. An index in the home rather than a scan within the work bound.
6. In one home what one request changes together, and nothing more: a home commits one request
   at a time.

## Checking a design

- A request that should commit is answered its result. `Rejected` with `#notPersistable`,
  `#resultNotAValue` or `ImmutabilityViolation` names the modelling error.
- `NotAdmitted(LimitExceeded(…))` names the bound passed.
- Test the request and its retry on one home, then on a simulated group (`tessera:testing`).
