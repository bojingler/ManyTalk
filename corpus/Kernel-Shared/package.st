"Shared managed storage (spec §4.14; ADR-011 C.2, E, H.2): SharedStorage as versioned cells
behind one access barrier, the bearer SharedReference (read-write or read-only), the owner-bound
SharedStorageControl, and the preliminary shareability assessment Object >>
boundaryAssessmentFor:mode: (Companion §5). Every stored value is boundary validated for repeated
sharing; every read and write is one linearizable event; compound operations over several cells
are unsynchronised until atomic: (M5). From stage 4 the manager may lend the whole storage
(SharedStorageControl >> footprint, ADR-018 B.5; failing until WS-A6). On the cells, two disciplined structures whose facades are
process-owned and whose SharedReference is what crosses: SharedDictionary (one writer by
convention, any number of readers; buckets of immutable SharedDictionaryEntry chains, so a
reader never sees a half-updated bucket) and SharedQueue (one producer, one consumer, bounded;
correct by construction through two single-writer counters). The waits of SharedQueue are
Processor yield polling until a wait primitive for shared cells exists."
Package { #name : #'Kernel-Shared', #requires : [ #'Kernel-Exceptions', #'Kernel-Collections' ] }
