"I am the diagnostics namespace of spec §31, not a lifecycle API. Implementation diagnostics
(physical workers, attempts and retries, conflict metadata, queue state, grant tables, admission
ledger occupancy) are exposed here, as class-side messages added by the runtime crates when the
corresponding machinery exists (stage 2 onwards). Everything answered here is an implementation
observation outside the logical lifecycle APIs and outside the Level 0 refinement guarantee
(§21.6, §33.1 last distinction): it must not be used to make application decisions that are
meant to have reference semantics. Diagnostic grant observations are distinct from ordinary
authority inspection (§4.16.7). I have no instances and, at stage 1, no messages."
Class {
	#name : #RuntimeDiagnostics,
	#superclass : #IdentityObject,
	#category : 'System'
}

{ #category : #'instance creation' }
RuntimeDiagnostics class >> new [
	^ self shouldNotImplement
]
