# Programming with TESSERA

TESSERA puts an application's objects in **homes**. Each home keeps **one serial history**,
replicated by a group of voters. A request changes a home's objects **at most once per key**,
however often it is sent, and every answer says honestly what is known. The specification is
[`spec/TESSERA_foundation_specification.md`](../../spec/TESSERA_foundation_specification.md);
this page is how to use it on ManyTalk. The design record is
[ADR-T01](../../docs/maintain/adr/ADR-T01-tessera-remote-objects.md). How to read each answer is
[answers.md](answers.md).

## The model

- **A home** holds a root object and everything it reaches. Its objects change only through its
  history: one entry after the other, the same on every replica (§1.2, §2.2).
- **A remote object** is an instance of a `TesseraObject` subclass, under the third root
  `RemoteObject`. It lives in one home and is the only kind of object that other homes and
  callers may reference. The kernel's collections and the values inside it are the home's own
  and never leave it (decision T16); a home keeps no object of any other class
  ([modelling.md](modelling.md)).
- **A stand-in** is how a caller holds a remote object: its OID and timeline, a value that crosses
  every boundary. A message sent to a stand-in from outside a turn is a **strict query** at its
  home (§1.1.4, §2.3).
- **A request** is a keyed change: a block, or a selector with arguments, run at the home in one
  turn, at most once under its **key** (timeline, home, caller, session, token; §1.4). Its result
  and effects are recorded in the home's history; a retry under the same key is answered from
  that record, never run again.
- **A turn** runs inside a transaction that is always abandoned. What it changed is encoded and
  committed as an entry, and every replica, the leader too, applies that entry (§1.2, ADR-T01 C).

## A first request

TESSERA §1.2's example is deployed in one image by `TesseraExampleDeployment`: a stock whose last
item two buyers race for. In a workspace of the image:

```smalltalk
| d alice |
d := TesseraExampleDeployment withStock: 1.
alice := d sessionFor: 'alice'.
d sell: 'order-1' for: alice.
d stock count
```

`sell:for:` is a keyed request of the send form:

```smalltalk
Tessera atomicOn: stock
    requestId: (aSession requestId: anOrderId)
    send: #sellOneFor:
    withArguments: { anOrderId }
```

and `TesseraExampleDeployment class >> reserveFrom:requestId:orderId:` shows the block form:

```smalltalk
Tessera atomicOn: stock requestId: requestId do: [
    | remaining |
    remaining := stock reserveOneOrFail.
    Tessera outbox enqueue: (TesseraShipOrder for: orderId).
    remaining ]
```

The reservation, the recorded value of `remaining` and the shipment instruction are one
transition, made at most once under `requestId`. A second buyer is answered with the recorded
rejection (`TesseraRejected`, sold out). `TesseraExampleDeployment walk` walks the example in the
browser tools.

## The rules of a turn

| Inside a turn | Why |
|---|---|
| Change the home's objects freely; they are private until the entry commits | The turn's transaction is abandoned and its change applied from the entry (§1.2) |
| No I/O, clock, entropy, spawn or send to another actor: refused before effect, the request `NotAdmitted` | A turn must be replayable; effects go through the outbox (§1.5) |
| Effects: `Tessera outbox enqueue: aValue` (a value or a live reference) | Each becomes a self-contained outbox item, recorded with the entry (§6.4.1) |
| A message to another home's object that the request did not declare is `Rejected(UndeclaredRead)`; declare it with `atomicOn:reading:testing:requestId:do:` (or its send form), a deeply immutable object for reading, any object for its flag alone; the home's leader stages a declaration of another home before the turn where its log reaches that home (TM5's slice 5b3a), on TM1's one-replica log it is answered `NotAdmitted(UnstagedDependency)`; the turn reads a declared deeply immutable object from a read-only copy of what was staged (a store into it is `Rejected(ImmutabilityViolation)`), a send that reads a declared mutable object is `Rejected(CrossHomeTransaction)`, and the flag test is answered from what was staged (TM5's slice 5b4); one of the turn's own home costs nothing | A turn reads at another home only what its request declared, staged before the turn runs (TESSERA §1.2 rules 2 and 3) |
| A block request's block must be clean: no `self`, `super`, instance or class-side variable, no `thisContext`, no captured `var` cell of an outer scope, no non-local return (`BlockClosure >> isClean`); otherwise `CleanBlockError` before anything is sent | It is shipped by its code identity and its captured values (decisions T18, T22) |
| A result is a value or a live reference to a remote object; anything else is recorded as a rejection (`#resultNotAValue`) | Only values and remote objects cross (T16) |
| A precondition (`atomicOn:requestId:provided:do:`) that does not answer `true` records a rejection | §1.2, REJ reason 2 |
| `publishDeeplyImmutable`, `deeplyImmutableCopy`, `isDeeplyImmutable` | Deep immutability (§1.1.3, T23) |
| A turn's code runs under a work bound of 1,000,000 steps; past it the request is `NotAdmitted(LimitExceeded(turnWork))` (a query `Unavailable`), recorded nowhere, and no handler or `ensure:` block inside outlives it | Edition 18 §1.3, R5.5: the home's own work for the three primitives above and for `enqueue:` is charged one step per object frozen or copied, or an instruction's encoded bytes / 64 (T47) |
| A `Warning` or a `Notification` that nothing handles goes on with its default action, as outside a turn. After a handler of yours has handed one on with `pass` or `outer`: an error of the action is signalled where the warning was, once the action has ended, so its `ensure:` blocks have run, restarts it offered are gone, and resuming the error answers the warning's signal; a second warning inside the action goes on without asking your handlers. An action that ends with `return:` or `retryUsing:` makes the request fail (`#CannotReturn`) | The turn itself runs the action of a warning that was handed on, in a handler of its own |
| `Transaction atomicNested:` in a turn: what its block enqueues and freezes is the turn's, and is discarded with its changes where an error leaves it; a rejection or a refusal of the turn in it ends the whole turn | Rejections belong to the request, not to a part of its transaction (§1.1.2) |
| A rejection of the turn (`UndeclaredRead`, `CrossHomeTransaction`, `ImmutabilityViolation`, …), or a refusal of `Tessera outbox enqueue:` or of a primitive in a query, ends the turn or the query there: no handler, no `ensure:` and no `ifCurtailed:` block of yours runs | TESSERA §1.1.2: no handler in a turn catches the rejection |
| A turn allocates at most 256 MiB of memory, kept or not; past it the request is `NotAdmitted(LimitExceeded(privateAllocation))` (a query `Unavailable`), and it ends as at the work bound. One allocation that is larger than what is left is refused before it is made. Deeply immutable copies have a bound of their own there, 4 MiB together as they are stored | Until ManyTalk 0.11 the caller of such a turn heard only that the outcome is not known. What the home allocates for the turn, to freeze or to copy, does not count toward the 256 MiB ([profile.md](profile.md), difference 11) |
| A turn makes at most 10,000 remote objects, kept or not; one more is `NotAdmitted(LimitExceeded(privateAllocation))`. Making one takes some 100 of the turn's steps | Each has its ID, and so its `identityHash`, from the moment it is made; what the turn drops is never given out again (§1.1.1) |
| A class's own `=` and `hash` must end and answer in every state of the object; what a `hash` writes may be undone | The home asks a key for its `hash` in a transaction that it discards. It sends them to a key of a `Set` or a `Dictionary` when it applies an entry, where no bound counts, neither on work nor on memory. In `deeplyImmutableCopy` and in the copies of staged objects it does too, within bounds like a turn's ([modelling.md](modelling.md), "The kernel's collections, and the hashed order") |
| A remote object's class (and its superclasses below `TesseraObject`) may not define `identityHash`, `==`, `isRemote`, `instVarAt:`, `instVarAt:put:`, or `basicNew` on its class side: a home with such a class does not open | The home sends them to a turn's objects with the work bound paused, where no method of yours may run (T47) |

## Keys, sessions and retries

- A **session** is issued to a caller by the identity authority:
  `TesseraSession issuedBy: anAuthority to: aCallerName utf8Encoded`.
- A **request ID** is the session and a token: `aSession requestId: aToken`. Choose the token
  from what identifies the operation in your domain (an order ID), never from time or chance.
- **Retry under the same request ID**, as often as needed, until the answer is final. A fresh token
  or session is a new request and may run a second time. `Tessera` already sends a delivery the
  home did not admit again under the same key, up to `Tessera attemptBound` times.
- Another binding under a key that completed is `TesseraRequestIdConflict`: a token names one
  operation.
- **Close a session** you have finished with at the identity authority, which closes it at every
  home (§1.5); closing it at one home closes it there alone. Its keys that never ran then answer
  `ClosedSession`, the proof that they never ran ([answers.md](answers.md), 'Closing a session').

## Sending from another process

In one image a request needs no more than the above. Between processes every connection is a secure
channel, on which both sides prove who they are (§6.5.4), so an application's process needs a machine
identity of its own. An operator prepares it once; your code sees little of it:

- **The operator admits the machine for its callers.** `expect: 'shop-1' roles: { TesseraTrustRecords
  caller: 'alice' utf8Encoded }` lets that machine speak for the caller `alice` and for nobody else. It
  enrolls when it starts and renews its credential by itself ([deploying.md](deploying.md), "Letting
  machines enroll" and "A caller").
- **Begin with the keeper**, `TesseraCredentialKeeper startOn:suite:at:telling:`, and open your
  channels over its `connections`: one to the identity authority for the session, one to a node for the
  requests. `TesseraNodeExample exchangeWithNode:port:authorityPort:` is a whole caller in one method.
- **Use one session for many requests.** The authority issues a caller at most as many sessions a minute
  as the deployment states, 600 unless told otherwise, and keeps each open for seven days at most.
- **A process that runs for days** calls the keeper's `step` from time to time, which renews its
  credential. Nothing in a request, a key or an answer changes with a credential.

What the authority and a channel may answer is in [answers.md](answers.md), "From the identity
authority".

## Reading without changing

- A message to a stand-in outside a turn is a strict query: logged, read on the leader, against
  everything committed before it (§2.3). A query that would store is refused
  (`TesseraMutationRequiresRequest`); a failing one signals `TesseraRejected`.
- A stale read (`TesseraHome >> readStale:minimum:`) reads one replica's applied state without the
  log, naming the revision it read; with a minimum position it waits for nothing and answers
  `NoCachedValue` when the replica has not reached it (T25).

## Copying a remote object

- **`aStandIn deepCopy`** answers a local copy with nothing remote left in it: ordinary objects of
  their classes, not remote, yours to change. Later requests do not change the copy, and changing
  the copy changes nothing at the home. It is made from one snapshot: a strict query at the
  object's home reads its graph at one revision and is logged as any strict read; no method of
  the object's class runs for it (ADR-T01 D.11, decision T53). A deeply immutable object of
  another home that the graph reaches is fetched from its home and copied in. It never changes,
  so the copy is still the state of one revision.
- **`aStandIn level1Copy`** copies the objects of the home in the same way and keeps every object
  of another home, mutable or immutable, as a stand-in of its class (T54).
- **A deep copy of a local object that holds stand-ins** copies a deeply immutable remote object
  in and refuses a mutable one (T57). Its one pass would read each stand-in at its own revision,
  and the copy could combine states that never held together. The stand-ins are asked once the
  walk of the local graph is complete, wherever the graph holds them (a slot, a member of a `Set`
  or a `Bag`, a dictionary's key or value), so also after the one transaction in which ManyTalk
  walks a graph that reaches a shared object (D180). Inside an application's own
  `Transaction atomic:` such a copy is refused (`insideTransaction`).
  The walk begins anew where it meets the first stand-in, as it does at a shared object. So a class's
  own `deepCopyInto:` or `postCopy` may run twice for one object, and should do nothing beside the copy.
- **A copy made while `allocateDuring:` selects a shared region** is the region's, whichever kind
  it is (`deepCopy`, `level1Copy`, or a deep copy of a shared graph that holds stand-ins): as
  ManyTalk allocates a deep copy where its caller allocates (D180), TESSERA allocates its own
  bookkeeping for the copy there too.
- **Classes match strictly** (T55): the copying image needs each class of the graph under the
  same name, with the same instance variables in the same order.
- **What is refused** signals `DeepCopyRefused`, with its `reason`, its `subject` and
  `isTransient` ([answers.md](answers.md)). `deepCopyIfRefused: [:refusal | ...]` answers the
  block's value instead of the copy.

### When a copy must cover mutable objects of several homes

TESSERA has no consistent read across homes (§1.1.2 item 3, "Nothing joins the steps"), so
`deepCopy` refuses rather than combine states that may never have held together. An application
that needs such a copy writes its own:

- **Several objects of one home that must agree:** let one remote object of that home hold them,
  and deep-copy that object. That is one snapshot at one revision.
- **Objects of several homes:** keep a version counter in each object, a field that every request
  changing what the copy covers increases. Deep-copy each object, then read the counters again
  (each a strict query). If none moved, the copies held together at the moment of the last copy,
  since each home's strict reads are ordered with its writes. If one moved, copy again:

```smalltalk
| var first var second |
[ first := stockA deepCopy.
  second := stockB deepCopy.
  stockA version = first version and: [ stockB version = second version ] ] whileFalse.
```

Bound the retries where the homes are busy; each round costs two snapshots and two queries.

## Limits

The profile P0-default-24's bounds hold (`TesseraProfile`), and a turn that passes one is
`NotAdmitted` and records nothing: at most sixteen effects or 64 KiB of encoded instructions, a
result of 64 KiB, a result nested 4,095 levels deep, an instruction 4,093 or an object 4,096
(`LimitExceeded(nesting)`; an `Array` in an `Array` takes two levels, and one that holds itself has no
end), a transition charged 960 KiB (R5.5), an entry of 1 MiB, 1,000,000 steps of
work (`LimitExceeded(turnWork)`; the port's steps, not edition 18's bytecodes, so the numbers are
not identical under both executors), and 256 MiB of memory allocated, kept or not, and 4 MiB of deeply immutable
copies as they are stored (`LimitExceeded(privateAllocation)`). A turn with effects is also refused,
`NotAdmitted(OutboxBacklogExceeded)`, when its outbox items do not fit what is left of the home's
outbox quota (32 MiB of pending items, §2.4); a turn without effects is not. The group's storage
is shared out by home and by class (§2.4): one home may fill an eighth of each voter's store with
its log and what it holds, and the group's homes together 70% of it. A node's store has 64 MiB, so a
home has 8 MiB there. A home at its quota refuses
what would grow it, `NotAdmitted(ResourceExhausted)`, and still answers reads; once its log alone
fills the quota, a status lookup or a retry of a request already recorded is `OutcomeUnknown` (§1.4
rule 5), and a query `Unavailable(resourceExhausted)`. A refusal makes the group's homes cut
checkpoints, so a request sent again under its key after a tick interval finds what room there is:
the logs dropped, and what has been retired gone. Retirement, closing sessions, the outbox's own
transitions and a new leader's readiness have shares of their own. A turn's cost grows with what it
writes, not with the size of its home ([modelling.md](modelling.md)).

## Where to go next

- [answers.md](answers.md): every answer and the caller's next step.
- [modelling.md](modelling.md): what a home may hold, what crosses, deep immutability, the
  collections' hashed order, and what a turn costs.
- [development.md](development.md): TESSERA's packages, its claims and its tests.
- [history-format.md](history-format.md) and [checker.md](checker.md): the histories the gate runs
  write and the checker written apart that reads them.
