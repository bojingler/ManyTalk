"Fixture of TransactionTest (ADR-019 L.1, L.6): a Notification subclass without an escape schema
of its own — schemas are not inherited (§19.11.2) —, so when a handler inside a transaction
forwards it, it crosses the abort boundary descriptively, as a TransactionFailure tagged with my
class name whose origin is #nonError and whose default action answers nil; unforwarded it stays
inside, as every Notification does."
Class {
	#name : #TransactionSchemalessNotificationFixture,
	#superclass : #Notification,
	#category : 'Kernel-Tests'
}
