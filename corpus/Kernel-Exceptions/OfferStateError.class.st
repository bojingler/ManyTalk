"I am signalled when an offer is answered or declined that is no longer pending: it has been
answered, declined or withdrawn, or it lapsed at the end of a process (spec §19.12.9, §19.12.11). An
OfferDescription is never answered, a pending offer's included; the LiveOffer is."
Class {
	#name : #OfferStateError,
	#superclass : #Error,
	#escapeSchema : { #tag : #OfferStateError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
