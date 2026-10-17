"Shared managed storage (spec §4.14; ADR-011 C.2, E): SharedStorage as versioned cells behind
one access barrier, the bearer SharedReference (read-write or read-only), the owner-bound
SharedStorageControl, and the preliminary shareability assessment Object >>
boundaryAssessmentFor:mode: (Companion §5). Every stored value is boundary validated for repeated
sharing; every read and write is one linearizable event; compound operations over several cells
are unsynchronised until atomic: (M5). SharedDictionary (single writer) and SharedQueue (one
producer, one consumer) arrive with the M2 corpus stream (ADR-011 H.2)."
Package { #name : #'Kernel-Shared', #requires : [ #'Kernel-Exceptions' ] }
