"Minimum-protocol error category (spec §4.11.4): an operation that is invalid for the current state of a transfer-result endpoint (§4.18.4)."
Class {
	#name : #TransferStateError,
	#superclass : #Error,
	#escapeSchema : { #tag : #TransferStateError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
