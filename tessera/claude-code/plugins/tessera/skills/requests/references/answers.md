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

`Tessera atomicOn:requestId:do:` and its send form answer or signal one of these. The façade has
already sent a delivery the home did not admit again under the same key, up to
`Tessera attemptBound` times.

| You get | It means | Next |
|---|---|---|
| a value, or a stand-in of a remote object | the request committed once; this is its recorded result | done; a retry answers the same |
| `TesseraRejected` (`reason`, `detail`) | the request is recorded as rejected: a precondition that did not answer true, a failure the operation signalled, a result that is no value, a message to another home's object (`UndeclaredRead`), a break of deep immutability | done; it stays rejected under this request ID, a retry answers the same |
| `TesseraRequestIdConflict` | the request ID already completed under another operation | a bug in the caller: one token names one operation |
| `TesseraRequestRetired` (its text `WasCommitted` or `WasRejected`) | the request ran once and its record was retired (§1.5, after `T_retire`): its result is gone, the disposition remains | done; it never runs again under this request ID, and no retry brings the result back |
| `TesseraUnavailable` | no authoritative answer now: the outcome may be unknown (the leader changed while it waited, the reply was lost), or the home could not admit it within the attempts | **retry under the same request ID**, later; its answer is authoritative once it comes. Its text says why: one naming `malformed` or a `LimitExceeded` bound will not change by retrying, fix the request |

A message sent to a stand-in from outside a turn is a strict query (§2.3):

| You get | It means | Next |
|---|---|---|
| a value, or a stand-in | the query's result, logged as an observation after everything committed before it | done |
| `TesseraMutationRequiresRequest` | the query would store into a published object, publish, or enqueue an effect | send it as a request |
| `TesseraRejected` | the query failed; the failure is ordered as a result is (a `NoOp` committed in its place) | done for this read |
| `TesseraUnavailable` | no answer now (no leader, a full queue, the leader lost while the observation waited) | read again later; nothing failed |

A request that keeps answering `TesseraUnavailable` while its outcome may be unknown is retried
with backoff, under the same request ID:

```smalltalk
sell: anOrderId for: aSession
    | id |
    id := aSession requestId: anOrderId.
    1 to: 5 do: [ :attempt |
        [ ^ Tessera atomicOn: stock requestId: id send: #sellOneFor: withArguments: { anOrderId } ]
            on: TesseraUnavailable
            do: [ :e |
                SystemClock sleepMillis: 100 * attempt.
                e return: nil ] ].
    ^ TesseraUnavailable new signal: 'no answer yet: retry later under the same request ID'
```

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
| `#outcomeUnknown` | no | the attempt may or may not have committed (§2.5) | retry the same key |
| `#notAdmitted` | no | this delivery proposed nothing; `text` names why: `QueueFull`, `BindingNotRetained`, `SessionUnverified`, `AllocationExhausted`, `LimitExceeded(…)` | retry the same key, except for `LimitExceeded`, which repeats |
| `#redirect` | no | this replica does not lead; `text` hints the leader | send to the leader, same key |
| `#malformed`, `#unauthorized` | no | refused before acceptance | fix the request |
| `#read` | yes | a strict query's result; `revision` its observation's | done |
| `#queryFailed` | yes | the query failed, ordered after a `NoOp` | done |
| `#mutationRequiresRequest` | yes | the query would change the home, ordered after a `NoOp` | use a request |
| `#unavailable` | no | no service now; a deposed leader answers its queries so | read again later |
| `#stale` | — | a stale read's result at `revision` of one replica, `text` { timeline. lineage } (T25) | use it as of that revision |
| `#noCachedValue` | no | the replica has not reached the minimum position asked | another replica, or later |

## Why it is safe to retry

A request runs at most once per key (§1.4): the home records the completion under the key in the
same entry as the change, and a delivery under a recorded key is answered from that record — a
retry of a recorded key is answered by a logged observation (§6.2). Deliveries of one key that
wait together are answered by one entry. So the retry loop above can never sell twice; a fresh
token could.
