"Structured execution (spec §10–12, §8.6–8.10, §27.6.4–27.6.6; ADR-018): task scopes and the
parallel collections and reductions, whose children cannot outlive the operation that created
them. TaskScope run: owns a scope whose forks (fork:, fork:under:, forkAll:, forkAll:under:)
settle before the scope exits; their results are owner-bound ScopedResults, a child's leases
reach it as its ChildAuthority, and one aggregate outcome — failure over cancellation over
success (§8.9, §10.5) — is delivered by join and at exit as a ScopeFailure, CollectionFailure or
ReductionFailure (StructuredFailure, at most K = 16 retained failures by position, §27.6.6), or as
outcome-mediated cancellation (§8.8). The parallel operations of Collection and ValueSequence —
parallelCollect:, parallelDo:, parallelCollectTransfer:, parallelFold:initial:,
parallelReduceFixed:initial:, parallelReduce:initial:, each with an under: form taking one plan
(ADR-013) — are extensions here, beside the scope they share.

This package is the skeleton of slice M4.0 (ADR-018 A.6): the classes with their comments and
every primitive registered as failing into its method body, which signals that structured
execution is not available yet. The machinery arrives with WS-F3 (scopes, forks, joins, exits,
collections, reductions, transfer collections), the plans' grants and leases with WS-A6 and
WS-A8 (Kernel-Ownership)."
Package { #name : #'Kernel-Structured', #requires : [ #'Kernel-Concurrency', #'Kernel-Ownership', #'Kernel-Collections' ] }
