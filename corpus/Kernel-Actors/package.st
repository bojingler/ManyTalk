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
no helping, no inlining — can start a later turn early. Mailboxes are unbounded or declare a
capacity with rejecting (MailboxFull) or waiting admission (Companion §3). ActorControl >> close
runs the lifecycle of §15.7 (#accepting, #closing, #terminated).

The safe compositions of §15.9 are documented on ActorReference: the correlation-identifier
pattern (§15.9.2) and the independent coordinator (§15.9.3); a request a turn makes to its own
actor, or a cycle of requests between actors, is a logical deadlock the runtime names in its
diagnostics but does not resolve (§15.9.1)."
Package { #name : #'Kernel-Actors', #requires : [ #'Kernel-Concurrency', #System ] }
