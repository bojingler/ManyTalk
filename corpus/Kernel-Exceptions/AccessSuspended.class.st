"Minimum-protocol error category (spec §4.11.3–4.11.4, §4.14.2, §4.15.6; ADR-019 I.1): authority
present but suspended by a live ordinary grant. I am an OwnershipError, so every OwnershipError
handler receives me (F-34.3-215); e class tells me apart from missing authority. The rule that
decides between us: an access is suspended exactly when it would be admitted were the live
ordinary grants that exclude the accessing execution removed — the leases through which it holds
its own authority stay. So I am signalled for the owner's alias into a footprint lent exclusively
to another holder or into another holder's fresh storage (a live allocation or default
allocation lease), for a holder's alias into a part it lent on (the builder's into a range it
lent), for a write under a read-only grant over storage the writer may otherwise write, and for
every access to a SharedStorage that a borrow suspends (its SharedReference is the authority);
an OwnershipError is signalled otherwise — missing or revoked authority: a stranger's, a
sibling's or a descendant's access, a write under one's own read-only lease (its permitted
mode), a write through a read-only SharedReference, an alias into a transferred unit. Signalled
before protected contents are touched. Inside a transaction a suspended access signals me in
the transaction (ADR-019 I.3).

Slice M5.0 declared me (well-known class 74) and the fault the runtime raises me for; WS-A9.1
gave the authority tables the verdict that answers it — every refusal of the grant table and of a
SharedStorage's grants is classified by the rule — and moved the stage-4 comparisons that observe
a suspended access to my name (ADR-019 I.1, Q.3). The waiting forms of SharedReference,
awaitAt: and awaitAt:put: (WS-A9.2, I.2), wait for the suspending grant instead of signalling me,
and signal me at once only when the waiting execution itself or one of its structured ancestors
holds that grant, which cannot return before the waiter settles (§4.14.2; F-34.3-217) — inside a
transaction too, where they otherwise roll the transaction back to wait for the grant's return
outside it (I.3, WS-A9.2b)."
Class {
	#name : #AccessSuspended,
	#superclass : #OwnershipError,
	#escapeSchema : { #tag : #AccessSuspended, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
