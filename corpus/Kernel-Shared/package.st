"Shared managed storage (spec §4.14; ADR-011 C.2, E, H.2): SharedStorage as versioned cells
behind one access barrier, the bearer SharedReference (read-write or read-only), the owner-bound
SharedStorageControl, and the preliminary shareability assessment Object >>
boundaryAssessmentFor:mode: (Companion §5). Every stored value is boundary validated for repeated
sharing; every read and write is one linearizable event; compound operations over several cells
are atomic only inside Transaction atomic:, whose commit publishes them at once (M5, ADR-019
D.3-D.5). From stage 4 the manager may lend the whole storage
(SharedStorageControl >> footprint, ADR-018 B.5; failing until WS-A6). On the cells, two disciplined structures whose facades are
process-owned and whose SharedReference is what crosses: SharedDictionary (buckets of immutable
SharedDictionaryEntry chains, so a reader never sees a half-updated bucket; since M5 every update
is a transaction that publishes the chain and the count together, so any number of writers and
readers share it, and the enumerations read one consistent snapshot; ADR-019 H.3, WS-C6.1) and
SharedQueue (one producer, one consumer, bounded; correct by construction through two
single-writer counters; since M5 new:producers:consumers: answers an AtomicSharedQueue for many
producers, many consumers or both, whose operations on a side of many run inside Transaction
atomic:, the mode recorded in the storage). The waits of SharedQueue are Processor yield polling
until a wait primitive for shared cells exists.

From stage 5 (ADR-019; slice M5.0 declares, the streams build): SharedReference >> awaitAt: and
awaitAt:put:, the waiting forms of at: and at:put: under a suspending ordinary grant (§4.14.2;
built by WS-A9.2: a FIFO queue per storage, woken at the borrow's return, no progress promised
against a borrower that never settles; inside a transaction, since WS-A9.2b, the transaction
rolls back and waits for the borrow's return outside the queue, then runs again, ADR-019 I.3),
and SharedRegion, a shared region of ordinary objects whose every slot is a shared
location (§4.14.5; built by WS-A9.4): created empty, filled by allocation under allocateDuring:
by any holder, read and written by every execution through the objects' methods — each access
one linearizable event, every store validated for repeated sharing —, and managed through its
RegionControl, which lends subregions, ranges or the whole region (ADR-019 J). Existing objects
never move into one; a transaction neither creates one nor makes its allocations visible before
it commits; an image keeps none (a build whose boot phase leaves one live refuses to save)."
Package { #name : #'Kernel-Shared', #requires : [ #'Kernel-Exceptions', #'Kernel-Collections' ] }
