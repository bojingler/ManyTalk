"Minimum-protocol error category (spec §4.11.4, §4.11.5): an operation that is forbidden in the current transaction, signalled before effect even when the operation would otherwise complete immediately (region creation, registration, code modification, ...)."
Class {
	#name : #TransactionEffectError,
	#superclass : #Error,
	#escapeSchema : { #tag : #TransactionEffectError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
