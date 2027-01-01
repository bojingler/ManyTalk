"Shared managed storage (spec §4.14; ADR-011 C.2, E, H.2): SharedStorage as versioned cells
behind one access barrier, the bearer SharedReference (read-write or read-only), the owner-bound
SharedStorageControl, and the preliminary shareability assessment Object >>
boundaryAssessmentFor:mode: (Companion §5). Every stored value is boundary validated for repeated
sharing; every read and write is one linearizable event; compound operations over several cells
are atomic only inside Transaction atomic:, whose commit publishes them at once (M5, ADR-019
D.3-D.5). The manager may lend the whole storage (SharedStorageControl >> footprint, ADR-018 B.5) or
ranges of its slots that it has registered (registerDisjointRanges:, §4.14.1). A transaction may
lend both, but register nothing. On the cells, two disciplined structures whose facades are
process-owned and whose SharedReference is what crosses: SharedDictionary (buckets of immutable
SharedDictionaryEntry chains, so a reader never sees a half-updated bucket; since M5 every update
is a transaction that publishes the chain and the count together, so any number of writers and
readers share it, and the enumerations read one consistent snapshot; ADR-019 H.3, WS-C6.1) and
SharedQueue (bounded; new: answers an AtomicSharedQueue, for many producers and many consumers, whose
operations run inside Transaction atomic:; new:producers:consumers: one with #one on a side or on both,
the mode recorded in the storage, and with one on both sides it is correct by construction through two
single-writer counters, without a transaction). Who waits at a SharedQueue sleeps until the other side's
counter changes (ADR-011's amendment 'A queue's wait').

From stage 5 (ADR-019; slice M5.0 declares, the streams build): SharedReference >> awaitAt: and
awaitAt:put:, the waiting forms of at: and at:put: under a suspending ordinary grant (§4.14.2;
built by WS-A9.2: an order for each slot, woken at the borrow's return, no progress promised
against a borrower that never settles; inside a transaction, since WS-A9.2b, the transaction
rolls back and waits for the borrow's return outside the queue, then runs again, ADR-019 I.3),
and SharedRegion, a shared region of ordinary objects whose every slot is a shared
location (§4.14.5; built by WS-A9.4): created empty, filled by allocation under allocateDuring:
by any holder, read and written by every execution through the objects' methods — each access
one linearizable event, every store validated for repeated sharing —, and managed through its
RegionControl, which lends subregions, ranges or the whole region (ADR-019 J). Existing objects
never move into one; a transaction neither creates one nor makes its allocations visible before
it commits; an image keeps none (a build whose boot phase leaves one live refuses to save).

From M7 (ADR-021 F.1, F.2; ADR-014's D19 amendment; ADR-019 K; slice WS-C8.1): WriteOnce, the
facility behind the once form of class-side bindings (§4.9.1) — one cell unbound until a first
store, which wins once and for all; a read while unbound evaluates the declared rule in the reading
process (inside the transaction when there is one) and publishes its result with one Transaction
atomic: of read-check-store; a later store is ImmutableError before effect; the unbound marker a
private region-0 object, so nil is bindable — and SharedCache, a cache of values over buckets of
immutable SharedCacheEntry chains with any number of writers, with a limit or without one, where a fill is one linearizable
write of its bucket that a concurrent fill may overwrite (lost, recomputed at the next lookup) but a
bucket is never inconsistent, and where a fill inside a transaction is deferred to the commit
through Transaction afterCommit: (K.2)."
Package { #name : #'Kernel-Shared', #requires : [ #'Kernel-Exceptions', #'Kernel-Collections' ] }
