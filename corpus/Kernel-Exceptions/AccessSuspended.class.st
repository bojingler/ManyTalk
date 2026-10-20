"Minimum-protocol error category (spec §4.11.3–4.11.4, §4.14.2, §4.15.6; ADR-019 I.1): authority
present but suspended by a live ordinary grant. I am an OwnershipError, so every OwnershipError
handler receives me (F-34.3-215). The rule that decides between us: an access is suspended
exactly when it would be admitted with every live ordinary grant removed — the owner's or a
holder's alias into a footprint lent exclusively to another holder, a write under a read-only
grant, an access to a SharedStorage a grant suspends —, and an OwnershipError otherwise (missing
or revoked authority: a stranger's access, an alias into a transferred unit). Inside a
transaction a suspended access signals me in the transaction; awaitAt: and awaitAt:put: wait for
the grant instead, outside one, or signal me at once when the waiter itself holds the grant.

Slice M5.0 declares me (well-known class 74) and the fault the runtime raises me for; WS-A9.1
gives the authority tables the verdict that answers it and moves the stage-4 comparisons that
observe a suspended access to my name (ADR-019 I.1, Q.3)."
Class {
	#name : #AccessSuspended,
	#superclass : #OwnershipError,
	#escapeSchema : { #tag : #AccessSuspended, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
