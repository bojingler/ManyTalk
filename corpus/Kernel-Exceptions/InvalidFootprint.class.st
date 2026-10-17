"Minimum-protocol error category (spec §4.11.4): an unsupported, malformed, stale or overlapping registration, including the use of a footprint descriptor that a structural mutation has invalidated (§4.13.4)."
Class {
	#name : #InvalidFootprint,
	#superclass : #Error,
	#escapeSchema : { #tag : #InvalidFootprint, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
