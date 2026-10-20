"Fixture of TransactionFailureTest (ADR-019 L.6): a TestFailure subclass without an escape schema
of its own — not an Error, not resumable, and its inherited default action ends the process —,
so it crosses a transaction's abort boundary descriptively, as a TransactionFailure whose origin
is #nonError. Before WS-T1.3 it reaches the boundary through the unwind its default action
starts; from WS-T1.3 on it crosses as every exception but an unforwarded Warning or Notification
does (L.1)."
Class {
	#name : #TransactionSchemalessFailureFixture,
	#superclass : #TestFailure,
	#category : 'Kernel-Tests'
}
