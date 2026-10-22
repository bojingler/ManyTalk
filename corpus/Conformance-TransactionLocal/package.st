"Conformance tests of transaction-local grants (spec §4.11.5–4.11.6, §4.14.2, §4.15.6, §4.16.5–
4.16.7, §16.1, §20.13; ADR-020 H.2, I, R.1; docs/conformance.md 'Stage 6 plan'): the 14 stage-6
rows the owner re-staged from stage 5 (D32) and the counterexample of §20.13 — a grant that a
closed child's plan establishes inside a transaction, which excludes conflicting access for its
lifetime without being an ordinary, externally published authority operation.

- ConformanceLocalGrantTest: a read-only transaction-local grant delaying an ordinary shared write
  without OwnershipError (F-34.3-080), across a transaction retry (F-34.3-081) and a final abort
  (F-34.3-082), until the member's delegates have settled too (F-34.3-083); an external borrow
  establishment coordinating instead of BorrowConflict (F-34.3-084); independent reasons still
  refusing — an ordinary grant beside a transaction-local one (F-34.3-085), a read-only reference
  (F-34.3-086); a suspended write cancelled unperformed (F-34.3-087); revalidation after the wait
  finding an independent change (F-34.3-088); no starvation under repeated reacquisition
  (F-34.3-089); grants visible only as diagnostics (F-34.3-091).
- ConformanceIllustrativeOutcomeTest: the required illustrative outcome of §34.3, behaviours 1 to
  5, when the granting transaction retries and when it aborts (R-34.3-01, two orders), and a retry
  settling children before restoring borrowed authority (F-34.3-025).
- ConformanceAuthorityPlanTest: the required executable counterexample of §20.13.2 —
  answers = #(#denied #updated), (storage at: 2) = 99 (R-20.13.2-01) — over the fixture
  ConformanceAuthorityPlanFixture, which provides the fixture's and the complete plan's
  selectors.

ConformanceTransactionLocalCase is the shared harness. WS-D6 wrote every test in its round 1
(ADR-020 R, S) as the specification demands; each skips at its start until WS-F4.1 (transaction-
compatible collections) and WS-A10.2 (their plans' grants inside attempts, returned at
establishment and abandonment; allocation leases in transactions) have merged — the slices of
ADR-020 S's table that verify these rows — and the stream that merges the last of them removes
the one line."
Package { #name : #'Conformance-TransactionLocal', #requires : [ #SUnit, #'Kernel-Transactions', #'Kernel-Structured', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Ownership', #'Kernel-Processes' ] }
