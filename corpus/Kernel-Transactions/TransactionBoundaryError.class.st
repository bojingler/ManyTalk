"I am signalled by resuming an exception reconstructed at a transaction's abort boundary (spec
§18.3; ADR-019 L.5, F-34.3-185): the reconstruction is a fresh exception delivered after the
rollback, below the boundary, so there is no signal point inside the discarded attempt to resume.
An Error with a typed escape schema. ProtectedSemanticsError stays the answer for an exception
reconstructed from a future's failure description.

Slice M5.0 declares me (ADR-019 A.2; reached by name, as TransactionEffectError is); WS-X1.1
makes exceptionResume answer me for the boundary kind and Exception >> resume: consult the
primitive before isResumable, so resuming an Error reconstructed at a boundary reports the
boundary."
Class {
	#name : #TransactionBoundaryError,
	#superclass : #Error,
	#escapeSchema : { #tag : #TransactionBoundaryError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Transactions'
}
