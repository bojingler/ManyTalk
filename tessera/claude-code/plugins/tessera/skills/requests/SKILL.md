---
name: requests
description: >-
  Writing TESSERA requests and handling their answers in a ManyTalk application: remote objects
  (TesseraObject subclasses) in homes and the stand-ins callers hold; Tessera
  atomicOn:requestId:do:, its provided: preconditions and its send form; sessions and request IDs
  and retrying under the same request ID; the rules of a turn (no effect but Tessera outbox
  enqueue:, no message to another home's object, clean blocks, results that are values or live
  references); strict queries and stale reads; and every answer — a recorded result,
  TesseraRejected, TesseraRequestIdConflict, TesseraRequestRetired, TesseraSessionClosed,
  TesseraSessionRetired, TesseraUnavailable, TesseraMutationRequiresRequest, and a home's raw
  responses (committed, rejected, retiredRequest, closedSession, sessionRetired, outcomeUnknown,
  notAdmitted, redirect, read, queryFailed, unavailable, stale) — with the caller's next step;
  closing a session (at the identity authority, TesseraAuthorityClient close:as:; at one home,
  Tessera closeSession:at:; T_session) and what its keys answer once it is compacted, alone or in a
  retired range. Use when code sends to a remote object, writes, sends or retries a TESSERA request,
  closes a session, or handles a TESSERA answer or error.
---

# TESSERA requests and their answers

TESSERA keeps an application's objects in **homes**, each with one serial history that a group of
replicas agrees on. A **request** changes a home's objects **at most once per key**, however often
it is sent, and every answer says honestly what is known (TESSERA §1.2, §1.4). This skill is how
to write requests and read their answers. The image is reached through the `manytalk` plugin's
server; its workflow (`manytalk:workflow`) and its language rules (`manytalk:language`) hold here
too.

## The one rule

**An operation that is not answered authoritatively is retried under the same request ID.** Never
make a fresh token or a fresh session for a retry: that is a new request, and it may run a second
time. The same request ID can be retried as often as needed; the home answers a recorded key from
its record and never runs it again.

## Writing a request

```smalltalk
| alice id |
alice := TesseraSession issuedBy: anAuthority to: 'alice' utf8Encoded.
"The token names the operation: an order ID, never time or chance."
id := alice requestId: anOrderId.
Tessera atomicOn: stock requestId: id do: [
    | remaining |
    remaining := stock reserveOneOrFail.
    Tessera outbox enqueue: (TesseraShipOrder for: anOrderId).
    remaining ]
```

- `stock` is a **stand-in**: the caller's form of a remote object, a value of its OID and timeline.
- The block form ships the block by its code identity and its captured values; the send form
  is `Tessera atomicOn: stock requestId: id send: #sellOneFor: withArguments: { anOrderId }`.
- `Tessera atomicOn:requestId:provided:do:` adds preconditions, blocks that must answer `true`;
  one that does not records a rejection.
- `Tessera atomicOn: order reading: { priceList } testing: { catalog } requestId: id do: [ … ]`
  (and its send form) declares what the turn reads at another home and whose flag alone it tests
  (§1.2 rule 2). The declarations are part of the binding: a retry with other declarations is a
  `TesseraRequestIdConflict`. A declaration of the turn's own home costs nothing; one of another
  home is staged by the home's leader before the turn, within its staged-byte bound and staging
  deadline, else `NotAdmitted(UnstagedDependency)` (send again) or
  `NotAdmitted(LimitExceeded(stagedBytes))` (it repeats). The turn reads a declared deeply
  immutable object from a read-only copy of what was staged, and the flag test is answered from
  what was staged.

## The rules of a turn

| Inside the request's block | Because |
|---|---|
| Change the home's objects freely | the turn runs in a transaction that is abandoned; its change is committed as an entry and applied by every replica |
| No I/O, clock, entropy, spawn or message to another actor: refused, the request `NotAdmitted` | a turn must be replayable |
| Effects only through `Tessera outbox enqueue: aValue` (a value or a live reference) | each becomes an outbox item recorded with the change |
| No message to another home's object it did not declare for reading: recorded as `Rejected(UndeclaredRead)`; one that reads a declared mutable object, `Rejected(CrossHomeTransaction)`; a store into a staged object, `Rejected(ImmutabilityViolation)` | a turn reads at another home only what its request declared (`reading:`), deeply immutable, staged before it runs |
| A clean block: no `self`, `super`, instance or class-side variable, `thisContext`, outer `var` cell or non-local return (`isClean`); otherwise `CleanBlockError` before sending | it is rebuilt at the home from its code and captured values |
| Answer a value or a remote object; anything else is recorded as a rejection | only values and remote objects leave a home |
| `publishDeeplyImmutable`, `deeplyImmutableCopy`, `isDeeplyImmutable` for immutable graphs | TESSERA §1.1.3 |
| At most 1,000,000 steps of work; past them `NotAdmitted(LimitExceeded(turnWork))`, recorded nowhere | Edition 16 §1.3, R5.5; the three primitives and `enqueue:` charged by R5.5's column (T47) |
| A `TesseraObject` subclass may not define `identityHash`, `==`, `isRemote`, `instVarAt:`, `instVarAt:put:` or a class-side `basicNew`; its home does not open | The home sends them to a turn's objects with the work bound paused (T47) |
| Stay within the profile's bounds (`TesseraProfile`: 16 effects, a 64 KiB result, a 960 KiB transition, a 1 MiB entry); past one the request is `NotAdmitted`, nothing recorded. A request with effects is also `NotAdmitted(OutboxBacklogExceeded)` while the home's outbox (32 MiB of pending items) has no room for them, and any request `NotAdmitted(ResourceExhausted)` while the group's storage for requests is full | Appendix A, §2.4 |

## Reading the answers

| You get | Next |
|---|---|
| a value or a stand-in | the recorded result: done |
| `TesseraRejected` (`reason`, `detail`) | recorded as rejected: done, it stays so under this ID |
| `TesseraRequestIdConflict` | the ID completed under another operation: fix the caller |
| `TesseraRequestRetired` | the request ran once, and its record was retired after `T_retire` (its text `WasCommitted` or `WasRejected`): done, the result is gone and it never runs again |
| `TesseraSessionClosed` | the session is closed at the home and the request never ran there (§1.4 rule 4): issue the work again under a **new session** |
| `TesseraSessionRetired` | the session was compacted at the home: `NoAdmissions` proves the request never ran there (issue it again under a new session); `HadAdmissions` or `NoDisposition` proves nothing about this request |
| `TesseraUnavailable` | not known now (the outcome may be unknown, or the home did not admit it): **retry under the same ID**, later; a text naming `malformed`, or a `LimitExceeded` bound other than `openSessions`, stays as long as the request and what it works on do, so change these |

Send it again under the same request ID by the restart that the signal offers. TESSERA waits longer each
time and never shows the ID, so that no handler can take another one:

```smalltalk
sell: anOrderId for: aSession
    | var left |
    left := 5.
    ^ [ Tessera
            atomicOn: stock
            requestId: (aSession requestId: anOrderId)
            send: #sellOneFor:
            withArguments: { anOrderId } ]
        on: TesseraUnavailable
        do: [ :e |
            left := left - 1.
            (left > 0 and: [ e canSendAgain ]) ifTrue: [ e invokeRestart: #sendAgain ].
            e pass ]
```

- **Ask `canSendAgain` first.** It is false where the same delivery would not be answered later either,
  and in another process than the one that asked. A handler that chooses without asking may have an
  earlier request sent again, whose handler it runs in.
- **Many requests at once:** `parallelCollect:answering:` with `(AnswerPlan on: TesseraUnavailable
  choose: #sendAgain with: #() times: 9)`. The callback captures the request IDs and the stand-in from
  temporaries, not the session and no instance variable.
- **Ask something else only after the handler** (`e return: nil`, then `ifNil:`), never inside it: a
  plan would send the first request again and nobody would hear of the second failure.

[references/answers.md](references/answers.md) has the whole, with the examples.

## Closing a session

A session is open for at most `T_session` (7 days) on the identity authority's clock; the
authority then closes it and certifies the closure to the homes. A caller that has finished with
a session closes it at the authority, which closes it everywhere (across processes
`TesseraAuthorityClient close: aSession as: aCallerName`, answered with the authority's
certification; each home learns of it when it next asks for certification); `Tessera closeSession:
aSession at: aStandIn` closes it at one home, on the home's record of the session or its statement
of issuance, never on the caller's word. After the closure a key of the session that never ran
answers `TesseraSessionClosed`: only that proves the work never ran, so only then issue it again
under a new session. Never abandon a session's unanswered request for a new session before.
At least `T_retire` later the home compacts the session, and its keys answer
`TesseraSessionRetired` with the session's disposition for the disposition period (30 days):
look unresolved work up before then. Sessions the authority certified together are compacted
together, to a retired range: a token of one answers `TesseraSessionRetired` with the session's
own disposition where the home kept one, and `NoAdmissions` for a session the home never saw.

## Reading without changing

- A message to a stand-in from outside a turn is a **strict query**, logged at the home. A query
  that would store, publish or enqueue answers `TesseraMutationRequiresRequest`: send a request
  instead. A failing one signals `TesseraRejected`; `TesseraUnavailable` means read again later.
- A **stale read** (the home's `readStale:minimum:`) reads one replica without the log and names
  the revision it read; with a minimum position it answers `NoCachedValue` until the replica has
  reached it.

## Below the façade

A raw delivery (`Tessera attemptOn:…`) or a caller in another process (`TesseraNodeClient`) sees
the home's `TesseraResponse` itself. [references/answers.md](references/answers.md) has every
`kind`, whether it is authoritative, and the next step: above all, `#outcomeUnknown` and
`#notAdmitted` are retried under the same key, `#redirect` goes to the leader it names, and
`#unavailable` to a query is no failure of the query.

## Proving it

Test a request the way TESSERA's own tests do: the request, its retry under the same ID (the same
receipt, no second effect), a rejection that stays rejected, a query after it. Run them in the
image (`run_tests`), then from the files with `manytalk test --project .` (`manytalk:testing`).

A project of its own can't build on TESSERA yet: the application's packages lie in `tessera/src` beside
TESSERA's, and `--project .` is meant in the directory `tessera/`.
