"Minimum-protocol error category (spec §4.11.4): an attempted allocation into, or structural change of, a region sealed by a transfer unit (§4.17.1)."
Class {
	#name : #RegionSealed,
	#superclass : #Error,
	#escapeSchema : { #tag : #RegionSealed, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
