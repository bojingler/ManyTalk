# Glossary

The specification uses a precise vocabulary. Section references are to
`spec/foundation_specification.md` unless marked *Companion*.

| Term | Meaning | Where |
|---|---|---|
| Abort boundary | The point a transaction's failure crosses: rollback first, then a reconstruction outside, never resumable. An exception that no handler inside accepts crosses it, except a `Warning` or `Notification`, whose default action runs inside unless a handler there forwards it | §18.1–18.3 |
| Acceptance (point) | The single indivisible event at which an effectful operation takes effect; before it nothing has happened, after it the operation is never reported as a pre-acceptance failure | §4.11.3, Companion §0 |
| Admission | The decision to accept a logical obligation (child, lease, endpoint, message) after securing the capacity to settle it | §27.6, Companion §3–4 |
| Admission ledger | Pre-reserved runtime records (child, lease, endpoint, aggregate) that make settlement possible without allocation | §27.6.9 |
| Allocation lease | Authority for a designated structured child to allocate fresh storage into a specified owned region during a bounded lifetime: explicit (requested in the plan), or the child's default allocation lease | §4.21 |
| Arrive-and-hold | The semantics of a named checkpoint under a schedule script: the arrival is recorded at once, then the process holds (a managed wait) while a declared predecessor has not been arrived at; an undeclared name is unconstrained | ADR-011 A.1, ADR-003 (schedule-injection hook), §27.1 |
| Authority plan | The borrow and allocation requests of one structured operation, validated together at its compound acceptance; part of the `CapturePlan` passed with `under:` (ADR-013) | §4.21.3 |
| Bearer capability | A capability whose passage delegates its permission (shared references, cancellation capabilities) | §4.14.3, §8.11.4 |
| Barrier (Level 0) | An operation at which speculation must settle before proceeding (observation, control, publication, transaction entry) | §22.3–22.6 |
| Base view / cut | The committed state at one serialization position from which a transaction reads | §16.7.2 |
| Binding block | `[:x \| ...] value: expr`, inlined by the compiler: the standard-Smalltalk form of an immutable local, to which `\| x \|` and `\| x := expr \|` desugar (ADR-004, ADR-012) | §6.8.4 |
| Boundary operation | A method that runs a block in another logical process or makes it a safe callable, declared in the corpus with `<boundaryBlock: position kind: #independent \| #structured>`; the compiler warns about a block literal sent to one that captures a `var` cell without a snapshot or a process-owned `self` (ADR-013 amendment, slice A13) | §6.8.2 |
| Boundary invocation | Executing a block as input for another logical process through a fresh environment built from its capture manifest | §6.8.2 |
| Boundary validation | Recipient-relative check that crossing data reaches a defined boundary protocol | §7 |
| Candidate outcome | A proposed result, failure or cancellation under unresolved assumptions; not application-visible | §16.7.8, §20.5 |
| Cancellation (request / delivery / accepted / masking) | Staged cooperative cancellation: a persistent request, delivery pending, acceptance at a cancellation point, unwinding, terminal outcome; the runtime may mask delivery during mandatory settlement | §8.1–8.4 |
| Cancelled-producer condition | The ordinary, non-resumable failure that `value`, `join` and a transfer claim signal in an observer whose independent producer was cancelled (`ProducerCancelled`), carrying the producer's cancellation description; it never cancels the observer | §9.3 |
| Capture manifest | The compiler-established list of lexical dependencies a block needs for boundary invocation | §6.8.3 |
| Capture plan | An explicit, descriptive request for non-default capture treatment (snapshot, live shared, borrowed); in the corpus the `CapturePlan` value passed with `under:`, which also carries the authority plan (ADR-013) | §6.8.6 |
| Claim | The one-shot operation by which a transfer receiver takes ownership of an escrowed unit | §4.19 |
| Closed child transaction | A per-callback transaction inside a parallel collection; merges into the parent in logical order, cannot publish globally | §20 |
| Completion | The runtime step that turns construction storage into an immutable, hashable value | §1.3, §1.9 |
| Default allocation lease | The allocation lease every structured child receives at acceptance, in the allocation domain its invoker had selected then; only the child reaches what it allocates until it settles, the invoker afterwards (ADR-018 A9) | §4.3, §4.21.2 |
| Deeply shareable value | A value every reference of which reaches a protocol permitting the passage | §1.6 |
| Deferred reference | An internal Level 0 placeholder for a not-yet-validated result; never application-visible | §25 |
| Definitive identity hash | A hash that is final before application code can observe it, including in tentative execution | §2.2 |
| Derived cancellation | Attempt-local cancellation caused by an established child outcome; discarded on retry, unlike external requests | §16.7.12 |
| Describer | An optional, off-by-default method a class names for failure export; runs contained in the failing execution before the trusted encoder, never inside it, outside conformance (ADR-016 §4) | §19.11 |
| Descriptive delivery | Delivery of a failure across a restricted boundary as a standard safe description — the protected type tag and explicitly converted payloads, truncation and omission marked — never as an instance of the original class; at an abort boundary a `TransactionFailure` (programming-model example 19) | §19.11.7, §19.8 |
| Descriptor | A runtime-protected description (region, footprint, transfer unit, value, schema) that identifies but grants nothing | §4.11.2, §1.7 |
| Diagnostics | Implementation observations (workers, attempts, grants) outside the logical lifecycle APIs and outside the Level 0 refinement guarantee | §31, §21.6 |
| Disjoint-borrow plan | A complete partition plan validated all-or-none before any callback runs | §4.16.3 |
| Effect classification | The category of a primitive or method (pure, managed read/write, external effect, …) that decides transaction legality and barriers | §30.1 |
| Equality domain | The nominal or exceptional domain within which value equality is defined | §1.7.2, §1.8 |
| Escape schema | A declarative description of how an exception's payload survives an abort boundary | §19.11 |
| Escrow | The ownership domain of a transfer unit between publication and claim; nobody has application access | §4.18.3 |
| Established outcome | A child outcome accepted at its logical position in the current parent attempt | §16.7.8 |
| Export projection | A class-header declaration of which fields describe an instance when a failure crosses a boundary; the trusted encoder applies it with raw slot reads (ADR-016 §3) | §19.11.5, §19.11.7 |
| Failure witness | Evidence justifying a failed child's outcome that survives the child's rollback | §16.7.9 |
| Forwarded exception | An exception a handler sends on with `pass`, `outer` or `signal`; inside a transaction, a forwarded `Warning` or `Notification` that no further handler inside accepts crosses the abort boundary | §18.1 |
| Footprint | Registered storage (subregion, range or union) that a borrow covers; never a transitive graph | §4.13.1 |
| Fresh-storage footprint | The storage allocated under an allocation lease, accessible only to its designated child until return | §4.21.5 |
| Grant (ordinary / transaction-local) | An accepted borrow; ordinary grants cause `BorrowConflict`/`OwnershipError` on conflict, transaction-local grants coordinate transparently with external operations | §4.11.6, §4.16.6 |
| Hand-over | A synchronizing transfer of a logical process, authority, an actor turn or a published reference between workers (release by the giver, acquire by the receiver); ADR-015 lists them | §5.3, §27.3 |
| Handle | A runtime-protected object standing for an obligation or an authority over one: the observation handle (`Future`), the owner-bound control handle (`Task`), the bearer cancellation capability, the transfer receiver; the §8.11.2 table says what each permits and how it crosses a boundary | §8.11, ADR-011 C.5 |
| Helping | A worker running another process's continuation with that process's context and authority | §27.3 |
| Hypothetical predecessor summary | A recorded prediction of an unresolved predecessor's contribution; authorises a candidate attempt only | §16.7.5 |
| Identity object / value object | The two branches of `Object`; identity objects have allocation identity, values have none | §1 |
| Immutable binding | A binding that cannot be rebound after initialisation, reflection included; imported by copying its reference. Method and block arguments, and plain or initialised temporaries (`\| x \|`, `\| x := expr \|`, ADR-012) | §6.8.4 |
| Irrevocable prefix | The reference-language events a process has established and can no longer discard | §23.7.3 |
| Level 0 | Implicit ordered speculation; an optimisation of reference semantics, optional for usefulness | §0, §21–26 |
| Logical process | A `Process`: stable identity, logical stack, bindings, handlers, authority; independent of physical workers | §5.2 |
| Managed discard | The baseline disposition of unclaimed transfer results: authority revoked forever, no callbacks, eventual reclamation | §4.20.1 |
| Minimal failure representation | A non-allocating failure record (category, reason, origin, flags) always available for safe reporting | §27.6.4 |
| Mutable lexical cell | A logical managed-storage cell declared `\| var y \|` (ADR-012); a capture needs an explicit policy or boundary validation fails before acceptance — snapshot in the minimum protocol; live shared and borrowed bindings are extensions ManyTalk does not provide, and a cell is not registrable storage | §6.8.5 |
| Nondelegable lease | An allocation lease its owner restricted so that its holder cannot redelegate it: a descendant request through it fails before acceptance with `OwnershipError`, and children forked while it is selected receive private allocation (`AllocationRequest >> nondelegable`) | §4.22.2 |
| Outcome-mediated cancellation | Cancellation delivered by observing a structured operation's cancellation-only outcome (a scope join, a collection, a reduction) rather than by a request against the observer; it belongs to the observer's own cancellation domain. Observing an independent producer's cancellation signals the cancelled-producer condition instead | §8.8 |
| Owner-bound capability | A capability usable only by its recorded principal; copying it does not change that | §4.11.2 |
| Physical worker | An OS thread executing logical work; may migrate processes and help | §5.3 |
| Plain access | A relaxed single-word load or store with no fence and no log: the access path of owned, actor-owned and immutable data after the authority probe (ADR-015) | §3.2, §4.2 |
| Private allocation | A structured child allocating in a process-owned region of its own instead of under a default allocation lease, on the plan's request (`AllocationRequest private`) or under a nondelegable selected lease; what it allocates leaves it only by transfer | §4.21.2 |
| Projected description | The fresh, bounded value an export projection produces: tag, safe class name, described fields and explicit marks; never the original object (ADR-016) | §19.5, §19.11.7 |
| Publication | Making effects visible outside the tentative domain (transaction publication, escrow publication, actor publication) | §16.1, §4.18.3, §22.2 |
| Quiescence | Coordinating in-flight accesses before an authority change takes effect | §4.8, §4.15.3 |
| Reference-free value | A completed value with no identity reference at any depth, marked at completion (FORMAT bit 14) and admitted across boundaries without a walk (ADR-016 §2) | §1.3, §7 |
| Reference language / executor | ManyTalk with Level 0 disabled; the oracle against which speculation is judged | §21.1, §34.2 |
| Region | A logical ownership domain: every object carries its region's subdivision tag from allocation; liveness stays ordinary reachability, so unreachable members are reclaimable at any time (ADR-002 amendment); may contain registered subregions and ranges | §4.2, §4.12 |
| Retired tag | A subdivision tag below the authority tables' high-water mark that no region holds any more: never reissued, it keeps one bit, the kind of its former owner (process or actor), so every verdict and classification stays what it was (ADR-018 G.3; storage since slice M4.0) | §4.2, §15.8 |
| Safe callable | A runtime-protected, repeatedly shareable handle to code plus an immutable capture template, invoked synchronously in the caller's process | §6.9 |
| Scoped result handle | The owner's handle on one fork of a task scope: it answers the fork's result once the fork has settled — waiting for it before, without closing the scope —, signals a no-result condition for a failed or cancelled fork, and cannot detach the fork | §10.3 |
| Sealed binding | A class-side or global binding that ordinary execution can no longer rebind: sealed after its class's initialisation (the boot phase for the corpus); only code modification rebinds it (ADR-014) | §4.9, §28.3 |
| Sequential lending | One footprint lent to an ordered sequence of invocations, one exclusive lease at a time | §4.16.4 |
| Settlement | The end of a structured child's execution authority: execution ended, cleanup done, authority returned, terminal outcome established | §8.9, §10.2, Companion §1 |
| Shared reference | A bearer capability for the slots of fixed-size shared storage, read-write or read-only | §4.14 |
| Shared region | A region created empty whose objects, allocated into it while it is selected, every execution may read and write, each slot access a shared access; its slots hold only repeatedly shareable data (from M5) | §4.14.5 |
| Snapshot capture | Copying a cell's current contents into a fresh invocation-private binding; requested for a `var` cell through a capture plan (`under: #(name)`, ADR-013) | §6.8.5 |
| Structured child | A child whose lifetime is bounded by a task scope or collection operation | §6.2, §10–12 |
| System service | The single owner of system state with several writers or with effects (`Transcript`, change notification, packages); globals hold only a sealed reference to it; an actor from M3 (ADR-014) | §4.9, §13 |
| Tag budget | The 32-bit tag space of an image lineage (2³² − 3 subdivision tags, never reissued) with the tags issued and the tag credits admissions hold against it; exhausting it is a resource failure at admission or region creation (ADR-018 G.3, D.2) | §27.6.2 |
| Transfer unit | A sealed, explicitly created owned region that moves between owners as a whole | §4.17 |
| Transfer-result endpoint | The single-recipient endpoint (Pending/Ready/Claimed/Abandoned/Failed/Cancelled) through which exclusive results move | §4.18–4.20 |
| Turn | One execution of an actor message in a fresh logical process holding actor authority; at most one active per actor | §13 |
| Typed reconstruction | A fresh, non-resumable instance of the schema's exception class, built by the runtime in the receiving domain with the declared payload and omission defaults and no constructor run; ordinary class-based handlers select it (programming-model examples 16 and 17) | §19.11.8 |
| Value descriptor | The immutable, runtime-protected description of a value class's fields, equality key, domain and constraints | §1.7.1 |
| Wait edge | What a parked process waits for (a future, a claim, a lease, a structured operation's scope, a mailbox, a checkpoint, a service completion, a deadline), recorded by the scheduler at park and reported by diagnostics as a kind, never as a record index or a worker | §31.1, ADR-011 B.1, ADR-018 A.1 |
| Witness (execution) | Evidence that a recorded execution is a permitted execution from its claimed entry state | §16.7.6 |
