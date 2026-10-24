**A failure across a transaction's boundary** (`tx_costs`' `failures`): the first run (18:21) was
marked (14.5 % before); the table is the repeat's (21:05, CPU 4.3 / 3.4), µs per failure, 20 000
failures per loop, with the medians and ranges of the eight environment sizes (19:04–19:22, four of
the eight sections quiet) beside it:

| failure | outside | inside | added beyond the empty transaction | eight sizes: median (range) | 78b3f1b | M6 round 1 (89e6034), inside |
|---|---:|---:|---:|---:|---:|---:|
| `Error signal: 'boundary'` (typed) | 1.85 | 18.55 | **15.71** | 15.5 (15.4–20.1) | 13.6 | 16.25–16.30 |
| `ConformancePayloadFailure`, 0 elements | 3.25 | 23.00 | **18.76** | 18.4 (18.2–24.1) | 15.8 | 19.10–19.75 |
| the same, 64 elements | 3.20 | 24.20 | **20.01** | 19.6 (19.4–20.7) | 16.4 | 19.95–20.25 |
| the same, 1 024 elements | 3.20 | 40.40 | **36.21** | 35.7 (35.4–35.9) | 32.4 | 35.10–35.15 |
| the reserved failure (L.7), against the same abort under a governor that never fires | 19.80 | 17.85 | −1.95 | −2.4 (−2.9 – −1.3) | −2.0 | — |

An exported failure costs 2 to 3 µs more than at 78b3f1b and at M6's round 1, believed (every size's
range starts above the old figures). The boundary's encoder and the rollback did not change since;
the image did — round 1 grew the corpus by a third, and the export's and the reconstruction's
Smalltalk side (the describers, `FailureDescription`, the escape schemas) runs over sends whose
cache placement moves with it, as the `Plain` loop's cross-check shows for its own ("Ownership
checks"). Not located by this pass (P1.2's builds and bisection, E.4 c). The size's cost is
unchanged: 17 ns per element of a bounded sequence.
