"Minimum-protocol error category (spec §4.11.4): an incompatible live ordinary grant (§4.11.3), including an attempt to unregister a footprint a lease depends on (§4.13.5)."
Class {
	#name : #BorrowConflict,
	#superclass : #Error,
	#escapeSchema : { #tag : #BorrowConflict, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
