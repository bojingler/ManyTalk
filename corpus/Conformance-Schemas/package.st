"Conformance tests for escape schemas and the trusted failure encoder (spec §19.2–19.11, §33.3;
ADR-011 F; docs/conformance.md 'Stage 2 plan', rows F-34.3-173 to F-34.3-179, F-34.3-182,
F-34.3-183, F-34.3-185, F-34.3-186, F-34.3-188): tag identity, schemaless subclasses, extraction without running methods
of the exception, reconstruction without constructors, typed delivery caught by class, omissions,
complete value payloads, descriptive delivery, bounded causal chains and non-resumable
reconstructions — exercised through FailureDescription class >> of: and reconstruct, which run the
same encoder a child's settlement runs — and, for F-34.3-188, through a future's awaitOutcome and
value (ADR-011 F.3). The fixture exception classes declare their schemas in #escapeSchema headers
and keep their counters in SharedStorage created at boot (ADR-009 P1)."
Package { #name : #'Conformance-Schemas', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Concurrency' ] }
