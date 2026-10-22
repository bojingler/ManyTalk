"Structured execution (spec §10–12, §8.6–8.10, §27.6.4–27.6.6; ADR-018): task scopes and the
parallel collections and reductions, whose children cannot outlive the operation that created
them. TaskScope run: owns a scope whose forks (fork:, fork:under:, forkAll:, forkAll:under:)
settle before the scope exits; their results are owner-bound ScopedResults, a child's leases
reach it as its ChildAuthority, and one aggregate outcome — failure over cancellation over
success (§8.9, §10.5) — is delivered by join and at exit as a ScopeFailure, CollectionFailure or
ReductionFailure (StructuredFailure, at most K = 16 retained failures by position, §27.6.6), or as
outcome-mediated cancellation (§8.8). The parallel operations of Collection and ValueSequence —
parallelCollect:, parallelDo:, parallelCollectTransfer:, parallelReduceFixed:initial:,
parallelReduce:initial:, each with an under: form taking one plan (ADR-013) — are extensions
here, beside the scope they share. There is no parallel sequential fold (§12.2 as revised on
2026-10-19): a fold whose every step depends on its predecessor is inject:into:.

Slice M4.0 (ADR-018 A.6) laid the classes down with every primitive failing into its method
body; WS-F3's round 1 runs task scopes — forks, joins, the exit protocol and its boundary, outcome
delivery (F3.1–F3.2) —, parallelCollect: and parallelDo: (F3.3), the reductions (F3.4) and
parallelCollectTransfer: (F3.5). The plans' grants and leases (WS-A6 and WS-A8, Kernel-Ownership) reach
the structured operations in WS-F3.6: a plan's borrow and allocation requests are accepted with the
children or the admission, all or none, and each child holds its leases in its ChildAuthority
(TaskScope class >> plan:for: converts an under: argument, in the home region under a selected
lease). SequenceableCollection >> parallelSort: is the kernel's first use of the collections
(ADR-018 F.7; WS-C5): read-only slices (Array >> asReadOnlyCopy) sorted by callbacks under the
sort block converted to a safe callable, merged in the invoking process, creating no region.

M6 (ADR-020 H): inside a transaction parallelCollect:, parallelDo: and the reductions run as
families of closed child transactions (WS-F4.1), their plans' grants and leases transaction-local
(WS-A10.2), the later members running ahead of their predecessors' establishment as candidates
within the speculation window (WS-F4.2, ADR-020 J.2–J.3), while parallelCollectTransfer: and task
scopes stay refused (§11.9.6, §10.6).
Collection's class comment states what that costs in failure-response latency (§20.12.3)."
Package { #name : #'Kernel-Structured', #requires : [ #'Kernel-Concurrency', #'Kernel-Ownership', #'Kernel-Collections' ] }
