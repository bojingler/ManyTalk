# ManyTalk — Lifecycle, Admission, and Boundary Validation Companion

## Status and relationship to the Foundation

This companion is normative. It completes the lifecycle and admission contracts of the **ManyTalk — Foundation Specification and Semantic Contract**.

It specifies:

- disposition of process-owned storage after process termination;
- callback process identity and its allocation and rollback domains;
- mailbox capacity and pre-acceptance waiting;
- resource failure during structured admission and execution;
- preliminary shareability queries versus synchronized boundary validation.

Unless explicitly amended below, Foundation semantics remain unchanged.

The two documents are published and revised together. The Foundation’s section “Companion document” divides the rules between them. Each rule has one normative statement, in one of the two documents. Where this companion repeats a rule that the Foundation states, the repetition is a summary of the Foundation’s statement.

**Acceptance**, **outcome establishment**, and **publication** remain distinct events. An implementation must not treat physical allocation, queue insertion into an internal work queue, or worker assignment as application-level acceptance.

---

# 1. Ordinary Process Termination and Owned Storage

## 1.1 Termination boundary

A logical process terminates only after:

1. Its application execution has ended.
2. Required application cleanup has completed.
3. Its structured descendants have settled.
4. Borrowed authority has been returned.
5. Its outcome has been validated and prepared under the owning facility’s result or failure protocol.
6. Mandatory ownership and endpoint lifecycle bookkeeping has completed.

The process cannot be reported as terminal while it or its structured descendants remain capable of exercising authority that termination is required to revoke or return.

An independent child is not a structured descendant merely because the terminating process created it.

The baseline does not provide abrupt process destruction that bypasses these obligations.

## 1.2 Process-owned regions

Termination does not transfer process-owned regions to:

- the process’s creator;
- an observing or joining process;
- a supervisor;
- a holder of the `Process` reference;
- a holder of a retained object alias or region descriptor.

After termination, the terminated process cannot exercise ownership authority. Retained owner-bound capabilities do not authorize another process to act in its place.

Storage that remains in the terminated process’s ownership domain becomes inaccessible to application protected-state access unless a separately declared recovery or disposition protocol provides an authorized successor.

The baseline provides no implicit successor.

Identity-only operations and permitted descriptive inspection remain available under their existing protocols. They do not restore access to stored contents.

## 1.3 Disposition is not rollback

Process termination does not undo:

- ordinary published mutations;
- accepted transfers;
- shared-storage writes;
- actor publications;
- external effects;
- independently accepted child creation.

Storage transferred before termination remains in its destination domain or in transfer escrow.

Shared storage remains usable through its surviving shared references. Loss of its owner-bound management capability does not invalidate those references.

Actor-owned storage does not become process-owned merely because a turn process allocated or accessed it. Turn-process termination follows the actor settlement rules and does not terminate the actor ownership domain.

## 1.4 Reclamation and resources

Inaccessible process-owned storage may be reclaimed when no application or runtime obligation requires its continued retention.

Termination does not promise immediate physical reclamation. A retained identity reference may preserve identity without granting protected-state access.

The runtime must not invoke arbitrary application finalizers with revived ownership authority merely to reclaim terminated-process storage.

Resources requiring externally effective disposal must use a declared resource-lifecycle protocol. Process termination alone does not imply successful closure, rollback, or disposal of such resources.

## 1.5 Unclaimed receiving endpoints

Before establishing process termination, the runtime automatically abandons every unclaimed transfer-result endpoint designated to that process, under Foundation §4.20.

This obligation:

- is independent of endpoint reachability;
- does not wait for a noncooperating producer to terminate;
- prevents subsequent claim;
- preserves the bookkeeping needed to dispose of a later valid transfer offer.

Already claimed units are not returned to escrow. If they remain process-owned at termination, §1.2 applies.

## 1.6 Surviving `Process` references

A surviving `Process` reference may identify the terminated process and expose its permitted immutable lifecycle record.

It must not provide an unrestricted path to:

- terminated-process storage;
- old lexical environments;
- exited activations;
- revoked capabilities;
- discarded transactional state.

Termination does not change the process’s allocation identity.

---

# 2. Callback Process Identity and Retry Domains

## 2.1 Logical allocation

Every accepted logical callback invocation has one application-visible `Process` identity.

The identity belongs to the logical invocation, not to:

- a worker;
- a scheduling batch;
- a physical attempt;
- a retry;
- a materialized stack representation.

The `Process` object uses runtime-protected storage. It is not an ordinary mutable allocation in the callback’s default allocation domain.

Its semantic allocation nevertheless has a defined lifetime and rollback domain under this section.

## 2.2 Nontransactional invocations

For a nontransactional structured operation, callback process identities are established by the operation’s logical admission contract.

Once an invocation is accepted, its process identity remains stable through:

- worker migration;
- suspension and resumption;
- physical inlining;
- Level 0 recovery;
- cancellation and cleanup;
- settlement and subsequent permitted observation.

A callback accepted but cancelled before executing application code still has its own logical process identity.

Lazy physical materialization must not change that identity.

## 2.3 Closed-child transactions

For a transaction-compatible collection or reduction, a callback’s `Process` identity belongs to the parent transaction attempt’s structured-invocation state.

It is not allocated inside the callback’s independently abortable child contribution.

Consequently:

- retry of that child preserves its logical `Process` identity;
- child failure or cancellation does not discard the identity merely because the child’s application-state contribution is discarded;
- rollback of the enclosing parent attempt discards the callback identity together with that attempt’s structured-invocation state.

A new execution of the structured operation after parent rollback establishes new callback identities. The runtime must not reuse discarded identities as identities of the new logical invocations.

A narrower recovery checkpoint may preserve an invocation identity only when the checkpoint preserves that invocation’s admission and its parent-local lifetime.

## 2.4 Process-local execution state

Stable process identity does not exempt process-local state from rollback.

On child retry, the runtime restores the callback’s applicable entry state, including:

- invocation-private lexical bindings;
- dynamic bindings;
- transactional process-local storage;
- supported reflective execution state.

Attempt-local derived cancellation is discarded or restored according to Foundation §16.7.12.

Independently recorded external cancellation remains effective.

Physical worker state must not supply replacement application state.

## 2.5 References and failure export

A callback `Process` reference is not automatically boundary-shareable merely because the object is runtime-protected.

Its passage remains subject to the declared `Process` reference protocol and the recipient’s permitted operations.

For failure export:

- a callback `Process` may qualify as a surviving reference across that callback’s child abort because its semantic allocation belongs to the parent attempt;
- it does not qualify as a surviving reference across rollback of the parent attempt that allocated it;
- causal descriptions may describe a discarded process without retaining a reference-resolution or execution capability.

No discarded process identity may remain accessible through a hidden reference in an exported failure.

## 2.6 Hashes, IDs, and materialization

A returned identity hash is definitive under Foundation §2.

If a process identity survives a retry, its identity hash and any assigned numeric ID survive unchanged.

If the identity is discarded, its numeric ID is not reused. A later invocation is a different identity object.

Lazy process creation does not exempt numeric-ID reservation from Foundation §2.5. An unresolved candidate must not permanently reserve IDs merely because it provisionally materializes callback processes.

---

# 3. Mailbox Capacity and Admission Waiting

## 3.1 Capacity contract

Each actor mailbox declares:

- its capacity, if bounded;
- the admission behavior when capacity is unavailable;
- whether any configured capacity can change;
- the synchronization rules for such changes.

For the minimum bounded-mailbox protocol, capacity counts accepted messages whose turns have not started and which have not otherwise been removed by cancellation or termination.

The active turn is not counted in this queue capacity. It remains subject to non-reentrant actor exclusion.

A mailbox created without a capacity declaration is bounded by the implementation’s published default capacity and admits by rejecting (Foundation §15.10).

A declaration of an unbounded mailbox removes the configured queue limit; it does not promise unlimited runtime resources. Such a mailbox is bounded by the runtime’s admission resources for accepted messages, whose exhaustion is a resource failure before acceptance (§3.7).

## 3.2 Required distinction between rejection and waiting

The corpus must distinguish:

1. **Rejecting admission** — capacity unavailability produces a distinguishable `MailboxFull` condition before acceptance.
2. **Waiting admission** — the sending continuation may suspend until admission can be attempted.

The selector names are a corpus choice.

Neither form accepts the message until the acceptance event defined in Foundation §15.2.

## 3.3 Pending admission

While a send is waiting for capacity:

- the message is not in the accepted mailbox sequence;
- no recipient application code may execute for it;
- associated ownership transfers have not occurred;
- no request has been accepted;
- the sender retains its existing authority, subject to unrelated valid authority changes.

A runtime may reserve internal bookkeeping or queue space. Such a reservation is not message acceptance and must be releasable on pre-acceptance failure or cancellation.

The wait must not retain a physical worker merely to preserve the sending continuation.

## 3.4 Cancellation while waiting

Waiting admission is a cancellation point.

If cancellation is delivered before acceptance:

- the send remains unaccepted;
- no associated transfer takes effect;
- pending admission reservations are released;
- the sender follows ordinary cancellation unwinding.

A recorded cancellation request alone does not determine the race.

If acceptance occurs first, the runtime establishes the accepted send’s continuation and any request result handle before delivering pending cancellation.

Cancellation after acceptance does not withdraw the message or reverse transfers unless a separate accepted-request cancellation operation does so under its own contract.

## 3.5 Revalidation before acceptance

An earlier capacity check or boundary check does not authorize later acceptance.

Immediately before acceptance, the runtime must establish that all admission conditions jointly hold, including:

- actor eligibility;
- available capacity;
- current transfer authority;
- valid outgoing references;
- compatible borrows and accesses;
- required mailbox, reply, and disposition resources.

Mutable transferred contents and revocable authority must be validated against the state that the acceptance event makes effective.

If admission fails, there must be no partial message acceptance or partial transfer.

## 3.6 Ordering and fairness

Mailbox FIFO order begins at acceptance.

The order in which concurrent senders begin waiting is not itself mailbox order.

A mailbox may specify a stronger admission-order policy. The minimum waiting protocol must not permanently starve an eligible pending admission solely through runtime admission policy while capacity continues to become available and competing messages continue to be accepted.

This does not guarantee acceptance when:

- the actor closes;
- capacity never becomes available;
- the sender is cancelled;
- boundary or authority requirements cease to hold;
- required resources are unavailable, which ends the wait with a resource failure (§3.7).

## 3.7 Closing and resource failure

Transition to `Closing` prevents all still-unaccepted sends from being accepted.

Pending senders must eventually receive the defined pre-acceptance actor-unavailable outcome, subject to scheduler service and cancellation arbitration.

Resource failure before acceptance leaves ownership unchanged and creates no accepted request. It is reported to the sender as a resource failure under both admission behaviors: a waiting send does not wait for runtime resources, and it releases its pending admission reservations (Foundation §15.10).

Resource failure after acceptance is not a `MailboxFull` or other pre-acceptance failure. The actor already owns the accepted message responsibility and must settle it through the applicable execution, cancellation, or termination protocol.

---

# 4. Structured Admission and Partial Progress

## 4.1 General rule

Admission failure must not erase already accepted children.

Every accepted child remains owned by its structured facility until settlement, even if later admission, scheduling, result assembly, or reporting fails.

Resources required for mandatory settlement, authority return, and minimal safe outcome reporting must be secured before the corresponding acceptance.

This does not require reserving every resource the child’s application computation might subsequently request.

## 4.2 Incremental task-scope forks

An ordinary task-scope `fork` accepts one child.

If a later fork fails before acceptance:

- that fork creates no child;
- its proposed grants do not take effect;
- earlier accepted children remain accepted;
- the failure is delivered synchronously to the scope owner.

The failed fork is not a failed child and does not receive a child-failure entry.

A caught fork failure does not, by itself, close the scope or cancel existing children. The owner may continue using the open scope.

If the failure escapes the scope body, ordinary scope-exit rules apply: unfinished children are cancelled as required, every accepted child settles, and the body failure participates in scope-exit arbitration.

## 4.3 Atomic plans

An atomic disjoint-borrow plan retains the all-or-none acceptance rule of Foundation §4.16.3.

Resource failure before plan acceptance establishes:

- no child from that plan;
- no lease from that plan;
- no callback execution.

Previously accepted children elsewhere in the scope are unaffected by the failed plan unless scope exit or another established outcome requires cancellation.

An implementation must not expose a partially accepted atomic plan merely because it internally allocated some child records before running out of resources.

## 4.4 Collection admission

A collection or reduction operation has one operation-admission point after establishing:

- its input positions or selected logical combining structure;
- common capture snapshots;
- its context;
- structural protection;
- its authority plan;
- mandatory settlement and reporting resources.

At this point, all required logical invocations are established as obligations of the operation.

Physical task creation, stack materialization, and runnable-queue insertion may occur later and incrementally. They are not additional application-level admission decisions.

For disjoint plans, this admission point also establishes the grants required by Foundation §4.16.3.

For sequential lending, operation admission establishes the invocation obligations; each later lease grant retains its separate acceptance point under Foundation §4.16.4.

## 4.5 Resource failure after collection admission

A runtime resource failure after operation admission but before all callbacks have executed is an **operation-level failure** unless it arose as an application failure within a particular callback.

The operation must:

1. Record the operation-level failure.
2. Request cancellation of unfinished invocations.
3. Prevent unstarted invocations from beginning ordinary application work once their cancellation has been accepted.
4. Settle every accepted invocation.
5. Return all grants and release structural protection.
6. Perform required transfer-result abandonment and disposition.
7. Deliver the structured failure.

An invocation that never began application execution may settle as cancelled without running an application body or body-local cleanup.

Its cancellation must not be misreported as a callback failure.

This section governs the invocations that a collection or reduction accepts at its operation-admission point. A child that is accepted individually, such as a future, a task, or a child of a task scope, records a safe resource failure of its own (Foundation §27.6.7).

The operation must not:

- silently omit the invocation;
- return a partial successful result;
- reinterpret the operation as having had fewer inputs;
- report post-admission failure as though no operation had been accepted.

## 4.6 Published effects and transactions

Outside a transaction, validly published callback effects survive later admission-support or resource failure.

Inside a transaction:

- child outcomes remain subject to ordered establishment;
- operation-level failure is delivered in the parent’s valid transactional execution;
- successful child contributions remain tentative;
- parent recovery or parent abort follows the Foundation transaction rules.

Resource failure does not authorize publication from an invalid candidate or bypass failure-witness validation.

## 4.7 Reporting under exhaustion

Failure to allocate a full aggregate does not release settlement obligations.

The runtime may use its declared minimal safe reporting representation, but must preserve:

- failure rather than success;
- failure-over-cancellation precedence;
- the distinction between child failure and operation-level reporting failure;
- absence of hidden references to discarded or inaccessible state.

---

# 5. Preliminary Shareability Queries and Boundary Authorization

## 5.1 Purpose

The corpus may provide a query equivalent to:

```smalltalk
value boundaryAssessmentFor: recipient mode: mode
```

Such a query is a preliminary assessment, not a boundary operation.

The query contract must identify the assessed passage mode, such as:

- repeated sharing;
- scoped borrowing;
- transfer publication;
- result return to an existing owner.

An unqualified `isShareable` query must define its exact default mode. It must not imply universal admissibility for every recipient and protocol.

## 5.2 Assessment results

A preliminary assessment may report:

- **Admissible under assessed conditions**
- **Inadmissible under assessed conditions**
- **Requires synchronized validation**

The assessment must not expose protected contents the querying process lacks authority to inspect.

If a decisive answer would require such access or unavailable synchronization, the query must return the indeterminate assessment or reject the inspection under its declared protocol. It must not bypass ownership to improve the answer.

## 5.3 No grant or reservation

A preliminary assessment does not:

- grant authority;
- extend a borrow;
- reserve a transfer;
- freeze outgoing references;
- prevent revocation;
- accept a child or message;
- publish a result;
- establish recipient access.

A positive assessment may become stale before use.

A negative assessment is not necessarily permanent: an explicit ownership, sharing, or representation change may make a later boundary operation valid.

## 5.4 Actual boundary operation

The operation that performs the passage remains responsible for validation at its own acceptance or publication point.

That operation must synchronize validation with relevant:

- mutations;
- revocations;
- borrow establishment and return;
- transfer acceptance;
- endpoint lifecycle transitions.

It must either establish an admissible passage or reject before performing the prohibited crossing.

The following pattern is not sufficient authorization:

```smalltalk
(value isShareable)
    ifTrue: [ uncheckedSend: value ].
```

No baseline query permits an unchecked boundary operation.

## 5.5 Caching and certificates

An implementation may cache immutable facts or reuse validated evidence.

Reuse is valid only when the actual boundary operation establishes that every relevant dependency remains valid.

An implementation-provided certificate is not an application authority grant unless a separately specified capability protocol explicitly makes it one.

A certificate protocol that pins authority, reserves capacity, or delays revocation is effectful and must declare acceptance, cancellation, lifetime, and cleanup semantics. It is not merely a shareability query.

## 5.6 Transaction and Level 0 classification

A preliminary query may execute transactionally or speculatively only when its declared inspection operations are compatible with that domain.

Its result and dependencies then belong to that tentative execution.

The query does not make an otherwise forbidden boundary operation transaction-compatible.

An actual boundary operation retains its own transaction classification and Level 0 barrier requirements.

---

# 6. Integration and Required Tests

These provisions supplement Foundation:

- §§4, 5, 8, and 9 for process termination;
- §§11–12, 16–20, and 28 for callback identity and rollback;
- §15 for mailbox admission;
- §§10–12 for structured admission;
- §§1.6 and 7 for shareability assessment.

Conformance tests must additionally cover:

- retained aliases and control capabilities after process termination;
- independent children surviving creator termination;
- shared references surviving manager termination;
- automatic abandonment of unreachable unclaimed endpoints;
- callback identity preserved across child retry but discarded across parent retry;
- failure export of a callback `Process` across child versus parent abort;
- mailbox-full rejection without transfer;
- a mailbox created without a capacity declaration rejecting a send beyond the published default capacity;
- runtime admission-resource exhaustion at a send reported as a resource failure before acceptance, with no message accepted and no transfer;
- a waiting send ending with a resource failure, without waiting, when runtime admission resources are exhausted;
- cancellation racing with waiting-send acceptance;
- actor closing while senders await capacity;
- outgoing-reference mutation between preliminary checking and acceptance;
- a caught fork resource failure leaving earlier children active;
- atomic-plan resource failure accepting no partial plan;
- post-admission collection resource failure settling unstarted invocations;
- transfer-result cleanup after post-admission failure;
- a positive shareability assessment becoming stale through revocation;
- actual boundary validation rejecting that stale assessment without partial effect.

> **A preliminary check predicts admissibility. Acceptance establishes responsibility. Settlement ends execution authority. None of these events substitutes for another.**