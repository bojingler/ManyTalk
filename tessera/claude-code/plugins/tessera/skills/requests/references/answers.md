<!-- A copy of tessera/docs/answers.md, its links as plain paths: the plugin carries it, since an
     installed plugin does not see the repository. Change both in the same commit (T36). -->

# Answers, and what to do next

Every answer of a TESSERA home has one meaning (§1.4, "One meaning per response"). Some are
**authoritative**: they report what the home's history records, and a caller may rely on them
for good. The others are **non-authoritative**: they say that this delivery got no answer of that
kind, and never take back an earlier authoritative one. The one rule underneath all of them:
**an operation that is not answered authoritatively is retried under the same request ID** — never
under a fresh one, which could run it twice. The model is in `tessera/docs/guide.md`.

## Through `Tessera` (the caller's façade)

`Tessera atomicOn:requestId:do:` and its send form answer or signal one of these. A request that the
home did not admit, for a reason that may end by itself, the façade has already sent again under the
same key: `Tessera attemptBound` deliveries in all, with a wait between them.

| You get | It means | Next |
|---|---|---|
| a value, or a stand-in of a remote object | the request committed once; this is its recorded result | done; a retry answers the same |
| `TesseraRejected` (`reason`, `detail`) | the request is recorded as rejected: a precondition that did not answer true, a failure the operation signalled, a result that is no value, a message to another home's object that the request did not declare for reading (`UndeclaredRead`) or that reads a declared mutable one (`CrossHomeTransaction`), a break of deep immutability | done; it stays rejected under this request ID, a retry answers the same |
| `TesseraRequestIdConflict` | the request ID already completed under another operation | a bug in the caller: one token names one operation |
| `TesseraRequestRetired` (its text `WasCommitted` or `WasRejected`) | the request ran once and its record was retired (§1.5, after `T_retire`): its result is gone, the disposition remains | done; it never runs again under this request ID, and no retry brings the result back |
| `TesseraChangeLost` (`hasResult`, `result`, `lineage`) | the request was carried out, and the home was restored from a backup that lacks its change (simulated runs only so far) | the application, or a person, decides whether the work is to be done again, as a **new request**; resuming the exception takes the old result |
| `TesseraSessionClosed` (its text names the session) | the request's session is closed at the home and the request never ran there (§1.4 rule 4, `ClosedSession`; §1.5): no key of the session will run there again | issue the work again under a **new session**: this answer is the proof that it never ran |
| `TesseraSessionRetired` (its text `NoAdmissions`, `HadAdmissions` or `NoDisposition`) | the request's session was compacted at the home (§1.4 rule 1): `NoAdmissions` proves that no key of the session ran there, so neither did this one; `HadAdmissions` that some key of it ran there, perhaps this one; `NoDisposition` proves nothing | with `NoAdmissions`, issue the work again under a new session; otherwise the application decides, a second execution is possible |
| `TesseraUnavailable` | no authoritative answer now: the outcome may be unknown (the leader changed while it waited, the reply was lost), or the home could not admit it within the attempts | **retry under the same request ID**, later; its answer is authoritative once it comes. Its text says why. One that names `malformed`, or a `LimitExceeded` bound other than `openSessions`, stays as long as the request and what it works on stay as they are: change these |

A message sent to a stand-in from outside a turn is a strict query (§2.3):

| You get | It means | Next |
|---|---|---|
| a value, or a stand-in | the query's result, logged as an observation after everything committed before it | done |
| `TesseraMutationRequiresRequest` | the query would store into a published object, publish, or enqueue an effect | send it as a request |
| `TesseraRejected` | the query failed; the failure is ordered as a result is (a `NoOp` committed in its place) | done for this read |
| `TesseraUnavailable` | no answer now (no leader, a full queue, the leader lost while the observation waited) | read again later; nothing failed |

A request that got no answer is sent again under the same request ID. The signal offers that as the
restart `#sendAgain`: whoever handles it chooses the restart, and TESSERA delivers the same request once
more. It waits before each delivery after the first: 50 to 100 ms, then twice as long each time, and 2.5 to
5 seconds in the end; only after `BindingNotRetained`, which says nothing of the home's load, not at all.
The handler may stand anywhere above in the process that asked. It never sees the request ID, so it cannot
take another one by mistake.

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

Here `stock` is an instance variable that holds the stand-in. How often to try is the caller's to say, and
there should be an end to it: a request that uses up its home's memory ends without an answer each time,
and each time its outcome is unknown. Without a handler the signal goes on as any other. A strict query that got no answer offers the restart
too.

**Ask `canSendAgain` before you choose.** It is true where the same delivery may be answered later: the
outcome is unknown, no leader is known, or the home refused the request for a reason that can end by
itself, as a full queue, a session that it cannot verify yet, or too many open sessions. It is false

- for a request that is malformed or another caller's, and for one that passes a bound of the profile
  (`LimitExceeded`, but for `openSessions`), as long as the request and what it works on are as they are;
- where no route leads to the home;
- in another process than the one that asked, as for whoever waits for a future: the request may be
  answered all the same, so send it again yourself, under the same request ID;
- once the handler has ended.

A handler runs on top of the signal that it handles, so the restart of that request is still there for
whatever fails in the handler. `canSendAgain` tells the two apart, and `invokeRestart:` alone does not.

Many requests at once take an answer plan of ManyTalk, since a handler outside `parallelCollect:` hears
of a lost answer only when the others have been ended:

```smalltalk
sellAll: someOrderIds for: aSession
    | shop requestIds |
    shop := stock.
    requestIds := someOrderIds collect: [ :each | aSession requestId: each ].
    ^ requestIds
        parallelCollect: [ :id |
            Tessera atomicOn: shop requestId: id send: #sellOneFor: withArguments: { id token utf8Decoded } ]
        answering: (AnswerPlan on: TesseraUnavailable choose: #sendAgain with: #() times: 9)
```

Each callback runs in a process of its own and has its own nine. It captures the stand-in from a
temporary and the request IDs, which are values. It cannot capture the session, nor `stock` itself, since
an instance variable is read from its object, and both belong to the process that calls.

A plan knows the restart by its name alone, and takes every `TesseraUnavailable` that nobody handles in
the callback. So a callback asks nothing else inside a handler of its own for `TesseraUnavailable`: where
that fails too, the plan finds the restart of the first request, sends that one again, and nobody hears
of the second failure. Ask after the handler, there and everywhere:

```smalltalk
sell: anOrderId orLookAt: anotherStock for: aSession
    | sold |
    sold := [ self sell: anOrderId for: aSession ] on: TesseraUnavailable do: [ :e | e return: nil ].
    ^ sold ifNil: [ anotherStock count ]
```

The first sale may still have been made. Who sends it again later, under its request ID, hears of it.

## A home's responses (`TesseraResponse`)

A caller below the façade — a raw delivery (`Tessera attemptOn:…`), another process through
`TesseraNodeClient` — sees the home's response itself, by its `kind`:

| `kind` | Authoritative | It means | Next |
|---|---|---|---|
| `#committed` | yes | committed; `outcome` the RES, `receipt` the RCPT, `revision` the completion's | done |
| `#rejected` | yes | recorded as rejected; `outcome` the REJ | done |
| `#requestIdConflict` | yes | the key completed under another binding | fix the caller |
| `#unrecorded` | yes, at its revision | a status lookup found nothing recorded under the key, at `revision`; an attempt may still arrive later | submit the request (same key), or look up again |
| `#retiredRequest` | yes | the key completed and its record was retired (§1.5); `disposition` is `#WasCommitted` or `#WasRejected`, the result is discarded; it answers every binding under the key, ahead of `#requestIdConflict` (§1.4 rule 2) | done |
| `#closedSession` | yes | the key's session is closed at the home, and the key has no completion there: it never ran and never will (§1.4 rule 4); `session` names it; it answers a lookup and an attempt alike, after rules 2 and 3 | issue the work again under a new session |
| `#sessionRetired` | yes | the key's session was compacted at the home (§1.4 rule 1, ahead of every other rule); `disposition` is `#NoAdmissions`, `#HadAdmissions`, or nil once the home dropped the record of it (§1.5) | as `TesseraSessionRetired` above |
| `#closed` | yes | a request to close a session (`TesseraSessionClose`) committed `SessionClose`, or found it committed; `revision` is the first closure's (§1.5) | done; it closes the session at this home only, the authority closes it everywhere |
| `#outcomeUnknown` | no | the attempt may or may not have committed (§2.5); from a home that was restored from a backup also: the key's session is older than the restoration, and the home does not know what became of the key (§6.4.4) | retry the same key; it never runs twice. A restored home may answer so for good: do the work again under a new session only once you know by other means that it was not done |
| `#notAdmitted` | no | this delivery proposed nothing; `text` names why: `QueueFull`, `BindingNotRetained`, `SessionUnverified`, `AllocationExhausted` (the home's reservation of OIDs or effect IDs is spent while the identity authority cannot be reached; the home asks it for a further range, and the same key commits once it answers, §1.1.1), `OutboxBacklogExceeded` (the home's outbox has no room for the request's effects, §2.4), `ResourceExhausted` (the group's storage for requests is full, §2.4), `Unreconciled` (the home was restored from a backup and is not back in service, §6.4.3; restoring is switched off in this profile), `UnstagedDependency` (a declared dependency of another home was not staged before the turn, §1.2 rule 3: its supplier did not answer within the staging deadline, the leader shed the attempt before it took a staging place because its own probe of that home had just failed (rule 8), its answer did not verify, or nothing is published under its OID; on TM1's one-replica log, which reaches no other home, every such declaration), `LimitExceeded(…)` (a bound of the profile: `transitionBytes`, `resultBytes`, `effectBytes`, `turnWork`…; `stagedBytes` when what the request declares does not fit the staged-byte bound, §1.2 rule 6; `openSessions`, which ends once a session closes at the home, §1.4) | retry the same key, after a wait, but at once after `BindingNotRetained`; `LimitExceeded` repeats, except for `openSessions`; `OutboxBacklogExceeded` repeats while the outbox is full, and in Phase 0a nothing drains it; `ResourceExhausted` until a checkpoint lets the voters drop their logs' prefix |
| `#redirect` | no | this replica does not lead; `text` hints the leader | send to the leader, same key |
| `#malformed`, `#unauthorized` | no | refused before acceptance; a request to close another caller's session is `#unauthorized` | fix the request |
| `#read` | yes | a strict query's result; `revision` its observation's | done |
| `#queryFailed` | yes | the query failed, ordered after a `NoOp` | done |
| `#mutationRequiresRequest` | yes | the query would change the home, ordered after a `NoOp` | use a request |
| `#unavailable` | no | no service now; a deposed leader answers its queries so, and a home whose storage for logged reads is full answers a query `resourceExhausted` (§2.4; a status lookup, or a retry of a request it recorded, it answers `#outcomeUnknown`, §1.4 rule 5), and one that was restored and is not back in service `Unreconciled` | read again later |
| `#stale` | — | a stale read's result at `revision` of one replica, `text` { timeline. lineage } (T25) | use it as of that revision |
| `#noCachedValue` | no | the replica has not reached the minimum position asked | another replica, or later |

A home that was restored from a backup says more beside an answer; one that never was answers `nil`, and `false` to `isLate`:

- `lineages`, `{ completed. serving }`: the recovery lineage that completed the request, in which the receipt's revision counts, and the
  one that answers. For a strict read the first is `nil`. A revision of an earlier lineage means nothing as a minimum position.
- `isLate` and `late`: the request completed in an earlier lineage and the home's state lacks its change; `late` is the record that
  says so. The façade signals `TesseraChangeLost` then.

## From the identity authority

A caller in a process of its own asks the authority for its sessions (`TesseraAuthorityClient`). What it
refuses signals `TesseraAuthorityRefused` with the reason as text, and records nothing. In one image the
two bounds have classes of their own under it.

| You get | It means | Next |
|---|---|---|
| a session's statement | the session is issued to this caller | use it for many requests |
| `TesseraAuthorityRefused`, `LimitExceeded(sessionRate)` (`TesseraSessionRateExceeded`) | the caller had as many sessions within the last minute as the deployment allows (§1.5) | go on under a session you have; otherwise ask again within a minute |
| `TesseraAuthorityRefused`, `LimitExceeded(openSessions)` (`TesseraOpenSessionsExceeded`) | as many sessions are open at the authority as the profile allows, 100,000 (§1.5) | ask again later; close sessions that you have finished with |
| `TesseraAuthorityRefused` with another text | the authority does not do this for the caller on this channel, as a session for another caller | a bug in the caller, or a role that the operator has not given its machine |
| `TesseraTrustRefused` | this machine does not trust the other one, or holds no credential that stands | the keeper's `refreshWithin:`, which asks for a credential at once; then the operator |
| `NetError`, or no channel | nobody took the connection, it broke, or the other side refused this machine, which it does not say | try again; whether the machine still stands the operator reads with `stateOf:` (`tessera/docs/deploying.md`) |

`#notAdmitted` with `SessionUnverified` says that the home cannot verify the session's statement, since
the credential that signed it fell below the floor. Ask the authority for the statement anew
(`TesseraAuthorityClient attest:as:`; §6.5.5), and send the request again under the same request ID.

## Copies of remote objects (`DeepCopyRefused`)

A stand-in's `deepCopy` and `level1Copy`, and a deep copy of a local object that holds stand-ins,
either answer a copy or signal `DeepCopyRefused` (ADR-T01 D.11, decisions T53 to T57).
`deepCopyIfRefused: [:refusal | ...]` answers the block's value instead. Retry only a transient
refusal.

| `reason` | `subject` | Transient | What it means, and the caller's next step |
|---|---|---|---|
| `mutableRemoteInLocalGraph` | the object's `TesseraQualifiedReference` | no | A local object being deep-copied holds a stand-in of a mutable remote object. Deep-copy that object by itself, or write the copy as the guide shows. |
| `mutableRemoteOfOtherHome` | the object's reference | no | The snapshot reaches a mutable object of another home. Use `level1Copy`, or copy that object by itself. |
| `tooLarge` | a size in bytes | no | The snapshot passes the result bound (64 KiB), or the fetched immutable parts pass the staged-byte bound (1 MiB). Publish a snapshot in a keyed request and copy that, or copy smaller parts. |
| `classMissing` | a class name, or a fetched object's class OID | no | This image lacks a class of the graph. |
| `shapeDiffers` | a class name, or the decoder's text | no | This image defines a class with other instance variables than the home's. |
| `notPublished`, `rejected` | the object's reference | no | Nothing is published under the OID, or the home refused the query. |
| `unverified`, `malformed` | the object's reference, or the decoder's text | no | An answer did not verify (a member's digest or flag) or did not decode. |
| `notStaged` | the object's reference | no | Inside a turn, only a declared deeply immutable object is copied; the turn records `UndeclaredRead` as for any send. |
| `insideTransaction` | the object's reference | no | The copy ran inside an application's `Transaction atomic:`, where the object's home cannot be asked. Copy outside the transaction. |
| `unreachable` | the object's reference | yes | No route to the home, or no authoritative answer from it. Try again later. |

## Closing a session

A session is open for at most `T_session` (Appendix A: 7 days) from its issuance, on the identity
authority's clock; the authority then closes it and certifies the closure to the homes (§1.5).
A caller that has finished with a session closes it at the authority, which closes it at every
home (§1.5): across processes `TesseraAuthorityClient close: aSession as: aCallerName`, which
answers the authority's certification that the session is closed; in one image the authority's
`closeSession:requestedBy:`. Each home learns of the closure when it next asks the authority for
the certification of closed sessions, at least every 6 hours and at once once 1,024 sessions have
closed there that no certification covers (Appendix A); a close request that carries the
certification closes the session at a home at once. `Tessera closeSession: aSession at:
aStandIn` closes it at one home only, on the caller's
evidence: the home's record of the session, or the session's statement of issuance where the
home has recorded nothing under it. The home never closes a session on a caller's word, and runs
no timer of its own: a session it cannot verify closes there only on the authority's
certification.

Once the session is closed at a home, a key of it that never ran answers `ClosedSession` there
(`TesseraSessionClosed`), the proof that the work never ran: only then issue it again under a new
session. A key that completed keeps its result until its record is retired.

At least `T_retire` after the closure is included in a qualifying checkpoint, and once every
completion of the session has retired, the home compacts the session: every token of it then
answers `SessionRetired` (`TesseraSessionRetired`) with the session's disposition there.
`NoAdmissions` still proves that the key never ran; `HadAdmissions` says that some key of the
session ran there. The disposition is kept for the disposition period (Appendix A: 30 days) and
then dropped; after that the answer proves nothing, and whether to issue the work again is the
application's decision. A caller with unresolved work looks it up before then.

Sessions are also closed and compacted together. The authority certifies a range of sessions
closed there; the home closes every session in it, those it never saw among them, and once each
has waited its delay it compacts the range to a retired range, which keeps one record for the
range in place of a record each (§1.5). A token of a session in a retired range answers
`SessionRetired`: with the session's own disposition where the home kept one for it
(`HadAdmissions` or `NoAdmissions`), and `NoAdmissions` for a session the home never saw, which
the certified range proves never ran there. The same holds below the horizon, the retired range
that begins at the deployment's first session.

## Why it is safe to retry

A request runs at most once per key (§1.4): the home records the completion under the key in the
same entry as the change, and a delivery under a recorded key is answered from that record — a
retry of a recorded key is answered by a logged observation (§6.2). Deliveries of one key that
wait together are answered by one entry. So the retry loop above can never sell twice; a fresh
token could.
