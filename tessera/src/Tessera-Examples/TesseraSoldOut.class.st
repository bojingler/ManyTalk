"I am signalled when a stock has no item left: an application-signalled failure, which the home records as Rejected (TESSERA §1.4, R7 reason 1) — the losing buyer's answer, for good, whatever is replenished later."
Class {
	#name : #TesseraSoldOut,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraSoldOut, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Examples'
}
