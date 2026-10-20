"Actors (spec §13–15, §15.9, §34.1 restricted stage; ADR-017): an actor is an identity with a
mailbox, actor-owned regions, a lifecycle and a sequence of turns. Actor spawn: answers the
owner-bound ActorControl; its reference — one ActorReference object per actor, so == is actor
identity — is shareable and reaches the actor only through messages: send: and its variants are
one-way, request: and its variants answer a Task whose observation is the reply future. A
message carries values (deeply shareable values, actor references, protocol objects; transfer
envelopes from slice A4.4), never a block: the receiving turn runs the actor's own method.

Every accepted message is a record of the admission ledger whose turn starts only when the
actor's previous turn ended, in a fresh process with fresh handlers and turn authority over the
actor's regions (§13.1–13.3, §14.1): a turn that waits keeps the actor's exclusion, and nothing —
no helping, no inlining — can start a later turn early. A mailbox declares a capacity with
rejecting (MailboxFull) or waiting admission (Companion §3), declares itself #unbounded — bounded
by the runtime's admission capacity alone —, or, without a declaration, has the published default
capacity, Actor defaultMailboxCapacity, and rejects (Foundation §15.10; slice A14). A send never
waits for runtime admission resources: their exhaustion is ResourceExhausted before acceptance. ActorControl >> close
runs the lifecycle of §15.7 (#accepting, #closing, #terminated). A terminated actor's record is
reclaimed once nothing in the runtime refers to it any more, and its slot serves a later actor
under a new generation (ADR-017, M4 slice 0): the actor's reference keeps its identity and name,
answers #terminated and refuses every message, and manytalk --ledger-actors bounds the actors
that exist at once. RuntimeDiagnostics actors lists the actors that exist, actorCounts counts
the reclaimed ones.

The safe compositions of §15.9 are documented on ActorReference: the correlation-identifier
pattern (§15.9.2) and the independent coordinator (§15.9.3); a request a turn makes to its own
actor, or a cycle of requests between actors, is a logical deadlock the runtime names in its
diagnostics but does not resolve (§15.9.1).

Actors are also the multi-writer pattern of M3 (ADR-017 open question 10): state with several
writers belongs to an actor — an ordinary Dictionary owned by the behaviour, updated by one-way
messages and read by requests, each turn atomic with respect to every other. Since M5
SharedDictionary takes any number of writers too, each update a transaction that a conflict runs
again (ADR-019 H.3); the actor stays the pattern for writers that must not retry (the
SharedDictionary class comment shows both). The
system services are actors too (ADR-014 §5, ADR-017 J): the Transcript service (TranscriptService,
also the default reporter of actors spawned without one, Actor defaultReporter) and
SystemChangeNotifier, both in System."
Package { #name : #'Kernel-Actors', #requires : [ #'Kernel-Concurrency', #System ] }
