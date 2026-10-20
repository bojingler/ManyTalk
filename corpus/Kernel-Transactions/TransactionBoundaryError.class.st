"I am signalled by resuming an exception reconstructed at a transaction's abort boundary (spec
§18.3; ADR-019 L.5): the reconstruction is a fresh exception delivered after the rollback, below
the boundary, so there is no signal point inside the discarded attempt to resume. The runtime
records every typed reconstruction at a boundary with the boundary kind, and a
TransactionFailure — delivered descriptively, or the reserved one under exhaustion — is of that
kind by its class; Exception >> resume: asks the primitive (primRefuseIfReconstructed) before it
consults isResumable, so resuming a reconstructed Error reports the boundary rather than its
non-resumability, and resuming a reconstructed resumable exception, such as a forwarded Warning,
signals me instead of resuming (F-34.3-230; the forwarding is WS-T1.3's). ProtectedSemanticsError
stays the answer for an exception reconstructed from a future's failure description
(F-34.3-185). I am an Error with a typed escape schema; M6's atomicNested: reuses me
(F-34.3-222).

Slice M5.0 declared me (ADR-019 A.2; reached by name, as TransactionEffectError is); WS-X1.1
made the exceptionResume primitive answer me for the boundary kind."
Class {
	#name : #TransactionBoundaryError,
	#superclass : #Error,
	#escapeSchema : { #tag : #TransactionBoundaryError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Transactions'
}
