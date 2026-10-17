"Minimum-protocol error category (spec §4.11.4): an inadmissible boundary crossing or stored reference (§7), for example a process-owned object captured for an independent child without an applicable protocol."
Class {
	#name : #BoundaryViolation,
	#superclass : #Error,
	#escapeSchema : { #tag : #BoundaryViolation, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
