"Conformance tests for interactive value evolution (spec §28.6; rows F-34.3-119 to F-34.3-123,
F-34.3-125 and F-34.3-126): descriptor-changing edits rejected or routed to a new concrete class,
old values keeping their class, domain, representation and hash, class-name rebinding leaving
existing values alone, migration constructing replacements without touching enclosing identity
objects, partial progress of an ordinary migration, container migration with key collisions and
changed domains, and old descriptors staying available for reflection and reconstruction. Row
F-34.3-124 (transactional replacement, stage 5; ADR-019 C.8, Q.1): a migration of an owned
Dictionary and a SharedDictionary inside Transaction atomic: undone by its failure and kept by its
commit — written by WS-D5 in M5's round 1, running since WS-T1.2 with WS-T2.1 (TL2 over
SharedStorage cells inside attempts)."
Package { #name : #'Conformance-ValueEvolution', #requires : [ #SUnit ] }
