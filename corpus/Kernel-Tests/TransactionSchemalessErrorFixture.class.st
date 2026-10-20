"Fixture of TransactionFailureTest (ADR-019 L.6): an Error without an escape schema of its own —
schemas are not inherited (§19.11.2) —, so it crosses a transaction's abort boundary
descriptively, as a TransactionFailure tagged with its class name whose origin is #error."
Class {
	#name : #TransactionSchemalessErrorFixture,
	#superclass : #Error,
	#category : 'Kernel-Tests'
}
