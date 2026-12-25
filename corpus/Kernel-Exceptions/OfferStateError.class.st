"I am signalled when an offer is answered or declined that is no longer pending: it has been
answered, declined or withdrawn, or it lapsed at the end of a process (spec §19.12.9, §19.12.11). An
OfferDescription is never answered, a pending offer's included; the LiveOffer is. An object of that
class which the runtime did not make describes no offer: it signals me for its restarts, too."
Class {
	#name : #OfferStateError,
	#superclass : #Error,
	#escapeSchema : { #tag : #OfferStateError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}
